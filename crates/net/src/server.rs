//! The listener: what it enforces, and one task for every client it lets in.

use std::collections::HashSet;
use std::future::Future;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use octane_protocol::{Header, Packet};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinSet;

use crate::caller::Callers;
use crate::cipher::SigningKey;
use crate::connection::{ConnectionEvent, ConnectionId};
use crate::keepalive::KeepaliveConfig;
use crate::origin::Origins;
use crate::proxy::Proxies;
use crate::rate_limit::RateLimitConfig;
use crate::socket;
use crate::traffic::Traffic;
use crate::web::Web;
use crate::wire::Certificate;

/// The largest WebSocket message the server will accept, from the reference implementation's
/// `MAX_FRAME_SIZE`.
///
/// Deliberately above the game frame ceiling: the WebSocket layer must be able to carry a maximal
/// frame, and refusing one here would refuse it before the framing layer could give a clear reason.
pub const MAX_WEBSOCKET_MESSAGE: usize = 500_000;

/// How long to leave the listener alone when it cannot accept, which is mostly for want of file
/// descriptors: the next attempt would fail as well, until somebody leaves.
const ACCEPT_PAUSE: Duration = Duration::from_millis(250);

/// How to ping a quiet connection.
///
/// What a ping looks like and which packet answers it is game knowledge, so the game layer supplies
/// both and this crate only decides when.
#[derive(Debug, Clone)]
pub struct Ping {
    /// The ping, built once and sent to every connection.
    pub packet: Packet,
    /// The packet a client answers with.
    pub pong: Header,
    /// How often to ping, and how long to wait.
    pub config: KeepaliveConfig,
}

/// Seals what goes over the connections; see [`cipher`](crate::cipher).
#[derive(Debug, Clone, Default)]
pub struct Sealing {
    /// What the hotel signs its half of a key with, if it does.
    pub signs_with: Option<Arc<SigningKey>>,
}

/// How many bytes may wait for a client. In a room with 1500 people who all walk and talk it is told about 200 KB a
/// second, so this is what a client missed that has not read for longer than anybody has [patience](ServerConfig::patience)
/// for. Packets that go to many are kept once, however many clients they wait for.
pub const MAX_WAITING: usize = 16 * 1024 * 1024;

/// What the server enforces on every connection.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// The web pages that may open a connection.
    pub origins: Origins,
    /// The proxies in front of the hotel.
    pub proxies: Proxies,
    /// The largest WebSocket message accepted.
    pub max_message: usize,
    /// The packet rate limits.
    pub rate_limit: RateLimitConfig,
    /// Headers exempt from the global rate limit — the room-entry burst. See
    /// [`GlobalLimit`](crate::GlobalLimit).
    pub exempt_from_global: Arc<HashSet<Header>>,
    /// How to ping, or `None` to let a quiet connection stay open for ever.
    pub ping: Option<Ping>,
    /// Who the hotel proves to be over TLS, if it speaks that itself.
    pub certificate: Option<Certificate>,
    /// Whether and how what goes over the connections is sealed.
    pub sealing: Option<Sealing>,
    /// How many bytes may wait for one client before it counts as unable to keep up.
    pub write_queue: usize,
    /// How long to wait for a client to do its part: to finish the handshake, to take in what it is
    /// sent, and to say goodbye.
    pub patience: Duration,
    /// Who answers web pages, or `None` when there is nothing here for them.
    pub web: Option<Web>,
    /// How long a web page may keep a connection for what it asks next.
    pub web_patience: Duration,
    /// How many connections one address may have that are not the game's, or 0 for as many as it likes. Proxies are not
    /// counted, as everybody behind one comes from the same address.
    pub web_per_address: usize,
    /// Where it is counted what goes over the connections.
    pub traffic: Arc<Traffic>,
    /// Packets to clients with something in them that is for nobody else, which is left out where packets are reported.
    pub secret: Arc<HashSet<Header>>,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            origins: Origins::default(),
            proxies: Proxies::default(),
            max_message: MAX_WEBSOCKET_MESSAGE,
            rate_limit: RateLimitConfig::default(),
            exempt_from_global: Arc::new(HashSet::new()),
            ping: None,
            certificate: None,
            sealing: None,
            write_queue: MAX_WAITING,
            patience: Duration::from_secs(10),
            web: None,
            web_patience: Duration::from_secs(30),
            web_per_address: 32,
            traffic: Arc::default(),
            secret: Arc::default(),
        }
    }
}

/// Accepts connections until `shutdown` completes, then waits for the open ones to end.
///
/// Each connection is served by its own task, so one slow client cannot hold up the others. What
/// happens on them goes to `events`, as whatever its receiver takes in.
///
/// Shutting down closes nobody: the connections end when whoever holds their
/// [`Outbound`](crate::Outbound) handles closes or drops them, with everything they were sent
/// delivered, and this returns when the last one has.
pub async fn serve<E>(
    listener: TcpListener,
    config: ServerConfig,
    events: Sender<E>,
    shutdown: impl Future<Output = ()>,
) where
    E: From<ConnectionEvent> + Send + 'static,
{
    let config = Arc::new(config);
    let mut clients = JoinSet::new();
    let callers = Callers::default();
    let (closes, is_closing) = watch::channel(false);
    let mut next_id: u64 = 1;
    let mut shutdown = std::pin::pin!(shutdown);

    loop {
        let accepted = tokio::select! {
            () = &mut shutdown => break,
            // Only so that the tasks that are over do not pile up.
            Some(_) = clients.join_next() => continue,
            accepted = listener.accept() => accepted,
        };
        let stream = match accepted {
            Ok((stream, _)) => stream,
            // Mostly a client that was gone before its turn came. Nothing that goes wrong here is a
            // reason to close the hotel to everybody else.
            Err(error) => {
                tracing::warn!(%error, "a connection could not be accepted");
                tokio::time::sleep(ACCEPT_PAUSE).await;
                continue;
            }
        };

        let id = ConnectionId::new(next_id);
        next_id = next_id.wrapping_add(1);
        let config = Arc::clone(&config);
        let events = events.clone();
        let (is_closing, callers) = (is_closing.clone(), callers.clone());
        clients.spawn(async move {
            socket::serve(id, stream, &config, &events, (is_closing, callers)).await;
        });
    }

    drop(listener);
    // Web pages keep a connection open for what they may ask later, which nobody waits for now.
    closes.send_replace(true);
    while clients.join_next().await.is_some() {}
}
