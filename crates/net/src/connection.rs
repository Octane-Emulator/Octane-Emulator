//! What a connection is from the outside: a handle to write to, and the events it reports.
//!
//! The game world is synchronous and owns its state exclusively; the connection layer is
//! asynchronous because a hotel has thousands of mostly-idle sockets and a thread each is the wrong
//! shape. The two meet here, and only here. The asynchronous runtime does not leak upwards: a
//! consumer holds an [`Outbound`], which is an ordinary `Send + Sync` handle, and receives
//! [`ConnectionEvent`]s on an ordinary `std::sync::mpsc` channel.

use std::fmt;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use polaris_protocol::{Header, Packet};
use tokio::sync::{Notify, mpsc};

/// Identifies a connection for as long as the server runs.
///
/// Handed out in order from one counter and never reused, so an event that arrives after a
/// connection closed cannot be mistaken for one about its replacement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ConnectionId(u64);

impl ConnectionId {
    /// The identifier as a number, for logging.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    pub(crate) const fn new(id: u64) -> Self {
        Self(id)
    }
}

impl fmt::Display for ConnectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "connection {}", self.0)
    }
}

/// Why a connection ended.
///
/// The detail behind a transport failure goes to the log rather than into this enum: a consumer
/// tears a session down the same way whichever of them it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    /// The client closed it, or the socket simply ended.
    PeerClosed,
    /// It was a Flash cross-domain policy request, which is answered and closed.
    PolicyRequest,
    /// The client would not stop sending past the rate limits.
    RateLimited,
    /// The client stopped answering pings.
    PongTimeout,
    /// The client could not keep up with what the server was sending it.
    Backlogged,
    /// What arrived was not a packet stream, and there is no way to resynchronise.
    MalformedStream,
    /// What arrived could not be opened with the key of the connection.
    BadSeal,
    /// The socket failed.
    Transport,
    /// The server asked for it, through [`Outbound::close`].
    Requested,
    /// Every handle to it was dropped, or whoever listens to its events has gone.
    Abandoned,
}

/// Where a connection comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    /// The other end of the socket.
    pub peer: SocketAddr,
    /// Whether that is one of the hotel's own proxies.
    pub is_proxy: bool,
    /// Whom that proxy says it is passing on, as far as it can be believed.
    pub passed_on: Option<IpAddr>,
}

/// Something that happened on a connection.
///
/// Delivered in order per connection. Every connection reports exactly one [`Self::Opened`] and, in
/// the end, exactly one [`Self::Closed`]. One that never gets through its handshake reports nothing:
/// there was no client yet.
#[derive(Debug)]
pub enum ConnectionEvent {
    /// A client connected and finished its WebSocket handshake.
    Opened {
        /// Which connection.
        id: ConnectionId,
        /// Where from.
        source: Source,
        /// How to write to it. Keep it for as long as the session lives: dropping every handle
        /// closes the connection.
        outbound: Outbound,
    },
    /// A whole packet arrived and passed the rate limits.
    Packet {
        /// Which connection.
        id: ConnectionId,
        /// Which packet.
        header: Header,
        /// Its body, without the length prefix or the header.
        body: Vec<u8>,
        /// When it was handed over.
        at: Instant,
    },
    /// A ping was answered, measuring the round trip to this client.
    Latency {
        /// Which connection.
        id: ConnectionId,
        /// How long the ping took to come back.
        round_trip: Duration,
    },
    /// The connection ended, and will report nothing further.
    Closed {
        /// Which connection.
        id: ConnectionId,
        /// Why.
        reason: CloseReason,
    },
}

/// Why a write did not go out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    /// The connection has closed, or is about to.
    #[error("the connection has closed")]
    Closed,
    /// The client is not reading as fast as the server is writing, and the connection has been
    /// asked to close.
    ///
    /// A client that cannot keep up is not playable, and a server that buffers for it without
    /// limit is a server one client can exhaust. The write is lost and the connection is closing;
    /// the consumer will get a [`CloseReason::Backlogged`] event.
    #[error("the client is too far behind, and the connection is being closed")]
    Backlogged,
}

/// A handle for writing to one connection.
///
/// Cheap to clone and usable from any thread, so a room worker can write to a client it is holding
/// without reaching into the connection layer.
///
/// **Dropping every handle closes the connection.** A consumer whose session is torn down needs no
/// separate close: letting the handle go is enough, and a connection nobody can write to cannot be
/// left holding a socket by accident. The two are not the same to the client, though. One that was
/// closed with [`close`](Self::close) is told the hotel is done with it and stays away; one whose
/// handles were dropped is told the hotel has gone, and will try to come back.
#[derive(Debug, Clone)]
pub struct Outbound {
    id: ConnectionId,
    writes: mpsc::UnboundedSender<Packet>,
    waiting: Arc<Waiting>,
    ending: Arc<Ending>,
}

impl Outbound {
    /// A handle and the end of it that the connection's own task keeps.
    pub(crate) fn new(id: ConnectionId, most: usize) -> (Self, Queue) {
        let (writes, packets) = mpsc::unbounded_channel();
        let ending = Arc::new(Ending::default());
        let waiting = Arc::new(Waiting {
            bytes: AtomicUsize::new(0),
            most,
        });
        let queue = Queue {
            packets,
            waiting: Arc::clone(&waiting),
            ending: Arc::clone(&ending),
        };
        let outbound = Self {
            id,
            writes,
            waiting,
            ending,
        };
        (outbound, queue)
    }

    /// Which connection this writes to.
    #[must_use]
    pub const fn id(&self) -> ConnectionId {
        self.id
    }

    /// Queues a packet. Its bytes are shared, not copied, however many clients it goes to.
    ///
    /// # Errors
    ///
    /// [`SendError::Closed`] if the connection has gone, or [`SendError::Backlogged`] if the client
    /// is too far behind — in which case the connection has also been asked to close.
    pub fn send(&self, packet: &Packet) -> Result<(), SendError> {
        if self.writes.is_closed() {
            return Err(SendError::Closed);
        }
        if !self.waiting.takes(packet) {
            // Asking to close here, rather than leaving it to the caller, is deliberate: a
            // caller that ignored the error would leave a wedged connection holding a session.
            self.ending.ask(CloseReason::Backlogged);
            return Err(SendError::Backlogged);
        }
        self.writes
            .send(packet.clone())
            .map_err(|_| SendError::Closed)
    }

    /// Asks for the connection to be closed once what is already queued has gone out.
    pub fn close(&self) {
        self.ending.ask(CloseReason::Requested);
    }

    /// Whether the connection has gone.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.writes.is_closed()
    }
}

/// The connection's own end of its [`Outbound`] handles.
#[derive(Debug)]
pub(crate) struct Queue {
    /// What is waiting to go out.
    pub(crate) packets: mpsc::UnboundedReceiver<Packet>,
    waiting: Arc<Waiting>,
    /// Whether the server wants the connection closed.
    pub(crate) ending: Arc<Ending>,
}

/// How many packets are taken out of a queue at once.
pub(crate) const AT_ONCE: usize = 256;

impl Queue {
    /// These have gone out, or are about to.
    pub(crate) fn let_go(&self, packets: &[Packet]) {
        let bytes = packets.iter().map(weight).sum();
        self.waiting.bytes.fetch_sub(bytes, Ordering::Relaxed);
    }
}

/// How much there is for a client that it has not been sent yet.
///
/// It is bytes that are counted and not packets. In a full room hundreds of small ones come within a moment, which is
/// no sign of a client that is behind.
#[derive(Debug)]
struct Waiting {
    bytes: AtomicUsize,
    most: usize,
}

impl Waiting {
    /// Counts one more packet, unless there is too much already. One that is larger than that by itself still goes to
    /// a client that has nothing waiting.
    fn takes(&self, packet: &Packet) -> bool {
        let more = weight(packet);
        let before = self.bytes.fetch_add(more, Ordering::Relaxed);
        let fits = before == 0 || before.saturating_add(more) <= self.most;
        if !fits {
            self.bytes.fetch_sub(more, Ordering::Relaxed);
        }
        fits
    }
}

/// How much of the room in a queue a packet takes: its bytes, and what it takes to keep it there at all.
fn weight(packet: &Packet) -> usize {
    packet.frame().len().saturating_add(size_of::<Packet>())
}

/// Word from the server that a connection is to end. What was asked first stands.
#[derive(Debug, Default)]
pub(crate) struct Ending {
    reason: OnceLock<CloseReason>,
    asked: Notify,
}

impl Ending {
    fn ask(&self, reason: CloseReason) {
        if self.reason.set(reason).is_ok() {
            self.asked.notify_one();
        }
    }

    /// Waits for the word, and says what it was.
    pub(crate) async fn asked(&self) -> CloseReason {
        self.asked.notified().await;
        self.reason()
    }

    /// Why the connection ends, if it does now: what was asked, or that nobody holds it any more.
    pub(crate) fn reason(&self) -> CloseReason {
        self.reason.get().copied().unwrap_or(CloseReason::Abandoned)
    }
}
