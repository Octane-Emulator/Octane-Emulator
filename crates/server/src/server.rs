//! The hotel and the network in front of it, joined.

use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::channel;
use std::thread::Builder;

use polaris_net::{Answers, Certificate, KeepaliveConfig, Ping, Sealing, ServerConfig, Web, serve};
use polaris_protocol::WriteError;
use tokio::net::TcpListener;
use tokio::sync::oneshot;

use crate::hotel::{Hotel, Message, OpenError};
use crate::house::House;
use crate::knowledge::Knowledge;
use crate::rcon::listen::listen;
use crate::reception::Reception;
use crate::session::{ENTRY_BURST, PONG, packet};
use crate::store::{Store, StoreError};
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
}

impl From<TcpListener> for Doors {
    fn from(web: TcpListener) -> Self {
        Self { web, rcon: None }
    }
}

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
        ..ServerConfig::default()
    };
    let reception = house.reception.clone();
    let origins = house.origins.clone();
    let rcon = house.rcon.clone();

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
    let knowledge = tokio::task::spawn_blocking(move || {
        Knowledge::gather(&*asked).map(|known| known.with_gamedata(&care, &*asked))
    })
    .await
    .map_err(|_| StoreError::Panicked)??;
    tracing::info!(
        furniture = knowledge.catalogue.len(),
        words = knowledge.words.len(),
        "the hotel knows what it needs"
    );

    let (inbox, messages) = channel();
    let hotel = Hotel::open(house, knowledge, &store, inbox.clone())?;
    let at_a_time = reception.at_a_time;
    let whisper = reception.whisper.clone();
    let reception = Arc::new(Reception::new(store, inbox.clone(), reception, origins));
    let web: Arc<dyn Answers> = match Whisper::new(reception.clone(), whisper) {
        Some(whisper) => Arc::new(whisper),
        None => reception,
    };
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
