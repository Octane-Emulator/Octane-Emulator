//! The hotel and the network in front of it, joined.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::mpsc::{Sender, channel, sync_channel};
use std::sync::{Arc, OnceLock};
use std::thread::Builder;
use std::time::Duration;

use octane_net::{
    Answers, Certificate, KeepaliveConfig, Origins, Ping, Proxies, Sealing, ServerConfig, Traffic,
    Web, serve,
};
use octane_protocol::{Header, WriteError};
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::command::Statistics;
use crate::emblem::page::Emblems;
use crate::gauges::page::Gauges;
use crate::hotel::{Hotel, Message, OpenError};
use crate::house::House;
use crate::housekeeping::packet::RESULT;
use crate::knowledge::Knowledge;
use crate::likeness::AlbumCare;
use crate::likeness::page::Likenesses;
use crate::pages::{Page, Pages, Plugins};
use crate::profile::ProfileCare;
use crate::rcon::RconCare;
use crate::rcon::listen::listen;
use crate::reception::{Enquiry, Reception, ReceptionCare};
use crate::session::{ENTRY_BURST, PONG, packet};
use crate::standing::Standings;
use crate::store::{Store, StoreError};
use crate::website::{Website, WebsiteCare};
use crate::whisper::Whisper;

/// Why the hotel closed, when nobody asked it to.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// It never opened.
    #[error(transparent)]
    Open(#[from] OpenError),
    /// What it has to know could not be read.
    #[error("what the hotel has to know could not be looked up: {0}")]
    Knowledge(#[from] StoreError),
    /// There is nothing to ping its clients with.
    #[error("the ping could not be written: {0}")]
    Ping(#[from] WriteError),
    /// It broke down.
    #[error("the hotel panicked")]
    Panicked,
}

/// Where the hotel listens.
#[derive(Debug)]
pub struct Doors {
    /// To clients, and to the pages they are on.
    pub web: TcpListener,
    /// To its own website, if it does.
    pub rcon: Option<TcpListener>,
    /// To whoever is at its own window.
    pub window: Window,
}

/// Where the hotel can be asked how it is, from when it opens.
#[derive(Debug, Clone, Default)]
pub struct Window(Arc<OnceLock<Sender<Message>>>);

impl Window {
    /// How it is. `None` if it is not open, or too busy to say.
    #[must_use]
    pub fn ask(&self) -> Option<Statistics> {
        let (answer, answers) = sync_channel(1);
        let hotel = self.0.get()?;
        hotel.send(Message::Asked(Enquiry::HowItIs(answer))).ok()?;
        answers.recv_timeout(Duration::from_secs(2)).ok()
    }
}

impl From<TcpListener> for Doors {
    fn from(web: TcpListener) -> Self {
        Self {
            web,
            rcon: None,
            window: Window::default(),
        }
    }
}

/// Packets to clients with something in them that is for nobody else.
const SECRET: [Header; 4] = [
    packet::LOGGED_IN,
    RESULT,
    octane_game::WITH_KEYS[0],
    octane_game::WITH_KEYS[1],
];

/// Runs a hotel for whoever comes to its `doors`, until `shutdown` completes and everybody is out.
///
/// # Errors
///
/// [`RunError`] when it could not open, or broke down.
pub async fn run(
    doors: impl Into<Doors>,
    house: House,
    store: Arc<dyn Store>,
    shutdown: impl Future<Output = ()>,
) -> Result<(), RunError> {
    let doors = doors.into();
    let mut config = ServerConfig {
        origins: house.origins.clone(),
        proxies: house.proxies.clone(),
        exempt_from_global: Arc::new(ENTRY_BURST.into()),
        ping: Some(Ping {
            packet: packet::ping()?,
            pong: PONG,
            config: KeepaliveConfig::default(),
        }),
        rate_limit: house.pace,
        web_patience: house.web_patience,
        web_per_address: house.web_per_address,
        secret: Arc::new(SECRET.into()),
        ..ServerConfig::default()
    };
    let reception = house.reception.clone();
    let origins = house.origins.clone();
    let rcon = house.rcon.clone();
    let website = house.website.clone();
    let profiles = (house.album.clone(), house.profiles);

    let sealing = reception.sealing.clone();
    let asked = Arc::clone(&store);
    // Made at once if it is not there, and not when the first client is at the door.
    let signs_with = tokio::task::spawn_blocking(move || {
        let known = sealing.signs.then(|| sealing.signet.key(&*asked));
        known.flatten().map(|(key, _)| key)
    });
    if reception.sealing.is_on {
        let signs_with = signs_with.await.map_err(|_| StoreError::Panicked)?;
        config.sealing = Some(Sealing { signs_with });
    }

    config.certificate = certificate(Path::new("ssl"));

    let asked = Arc::clone(&store);
    let care = house.gamedata.clone();
    let gather = move || {
        // Nobody is here yet who would have to be told that they have something back.
        if let Err(error) = asked.clear_lost_chests() {
            tracing::error!(%error, "what was in chests that are gone stays there");
        }
        if let Err(error) = asked.clear_lost_scores() {
            tracing::error!(%error, "what was on boards that are gone stays there");
        }
        Knowledge::gather(&*asked).map(|known| known.with_gamedata(&care, &*asked))
    };
    let knowledge = tokio::task::spawn_blocking(gather)
        .await
        .map_err(|_| StoreError::Panicked)??;
    tracing::info!(
        furniture = knowledge.catalogue.len(),
        words = knowledge.words.len(),
        "the hotel knows what it needs"
    );

    let (inbox, messages) = channel();
    // A window is of one hotel.
    let _ = doors.window.0.set(inbox.clone());
    let hotel = Hotel::open(house, knowledge, &store, inbox.clone())?;
    let at_a_time = reception.at_a_time;
    let front = Front {
        store,
        hotel: inbox.clone(),
        rcon: rcon.clone(),
        website,
        proxies: config.proxies.clone(),
        reception,
        origins,
        profiles,
        traffic: Arc::clone(&config.traffic),
    };
    let web = tokio::task::spawn_blocking(move || front.open());
    let web = web.await.map_err(|_| StoreError::Panicked)?;
    config.web = Some(Web::new(web, at_a_time));
    let (closed, mut has_closed) = oneshot::channel::<()>();
    let thread = Builder::new()
        .name("hotel".to_owned())
        .spawn(move || {
            hotel.run(&messages);
            // Dropped in a panic as well, so nobody waits for a hotel that has broken down.
            drop(closed);
        })
        .map_err(OpenError::from)?;
    let _lights = LightsOut(inbox.clone());

    let site = doors
        .rcon
        .map(|listener| tokio::spawn(listen(listener, rcon, inbox.clone())));
    let events = inbox.clone();
    let closing = async {
        tokio::select! {
            () = shutdown => {}
            _ = &mut has_closed => {}
        }
        // It may have closed by itself.
        drop(inbox.send(Message::Close));
    };
    serve(doors.web, config, events, closing).await;
    if let Some(site) = site {
        site.abort();
    }

    // The last connection has ended, which was the hotel's doing: it has nothing left to do but
    // write down who was in it.
    match tokio::task::spawn_blocking(move || thread.join()).await {
        Ok(Ok(())) => Ok(()),
        _ => Err(RunError::Panicked),
    }
}

/// Has the hotel close when nobody runs it any more.
///
/// It writes to itself, so its thread would never see that all others have gone: whoever drops [`run`] before it is
/// done, as a test does that ends, would leave the hotel and all its workers behind.
struct LightsOut(Sender<Message>);

impl Drop for LightsOut {
    fn drop(&mut self) {
        // It may have closed already.
        drop(self.0.send(Message::Close));
    }
}

/// What those who answer pages need.
struct Front {
    store: Arc<dyn Store>,
    hotel: Sender<Message>,
    rcon: Box<RconCare>,
    website: WebsiteCare,
    proxies: Proxies,
    reception: ReceptionCare,
    origins: Origins,
    profiles: (AlbumCare, ProfileCare),
    traffic: Arc<Traffic>,
}

impl Front {
    /// Has them take their places. This may wait for the database.
    fn open(self) -> Arc<dyn Answers> {
        let whisper = self.reception.whisper.clone();
        let website = Website::new(
            self.website,
            self.rcon,
            self.proxies,
            Arc::clone(&self.store),
            self.hotel.clone(),
        );
        website.warn();
        let (store, hotel) = (Arc::clone(&self.store), self.hotel.clone());
        let reception = Reception::new(store, hotel, self.reception, self.origins);
        let guard = reception.guard();
        let standings = Standings::new(Arc::clone(&self.store), guard.clone());
        let (store, hotel) = (Arc::clone(&self.store), self.hotel.clone());
        let likenesses = Likenesses::new(store, hotel, guard.clone(), self.profiles);
        likenesses.tidy();
        let (store, hotel) = (Arc::clone(&self.store), self.hotel.clone());
        let gauges = Gauges::new(store, hotel, guard.clone(), self.traffic);
        let emblems = Emblems::new(self.store, self.hotel, guard);
        let pages: Vec<Box<dyn Page>> = vec![
            Box::new(website),
            Box::new(emblems),
            Box::new(standings),
            Box::new(likenesses),
            Box::new(gauges),
            Box::new(Plugins),
        ];
        let pages: Arc<dyn Answers> = Arc::new(Pages::new(pages, Arc::new(reception)));
        match Whisper::new(Arc::clone(&pages), whisper) {
            Some(whisper) => Arc::new(whisper),
            None => pages,
        }
    }
}

/// Who the hotel can prove to be, if there is a certificate in this folder. Without one it speaks no TLS itself, and one
/// that is of no use is as good as none.
fn certificate(folder: &Path) -> Option<Certificate> {
    let chain = std::fs::read(folder.join("cert.pem"));
    let key = std::fs::read(folder.join("privkey.pem"));
    let (chain, key) = match (chain, key) {
        (Ok(chain), Ok(key)) => (chain, key),
        (Err(error), _) | (_, Err(error)) => {
            if error.kind() != ErrorKind::NotFound {
                tracing::warn!(%error, "the certificate cannot be read, so the hotel speaks no TLS");
            }
            return None;
        }
    };
    match Certificate::read(&chain, &key) {
        Ok(certificate) => {
            tracing::info!("the hotel speaks TLS: pages connect with wss");
            Some(certificate)
        }
        Err(error) => {
            tracing::warn!(%error, "the certificate is of no use, so the hotel speaks no TLS");
            None
        }
    }
}
