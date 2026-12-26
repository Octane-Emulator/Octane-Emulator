//! What a connection is from the outside: a handle to write to, and the events it reports.
//!
//! The game world is synchronous and owns its state exclusively; the connection layer is
//! asynchronous because a hotel has thousands of mostly-idle sockets and a thread each is the wrong
//! shape. The two meet here, and only here. The asynchronous runtime does not leak upwards: a
//! consumer holds an [`Outbound`], which is an ordinary `Send + Sync` handle, and receives
//! [`ConnectionEvent`]s on an ordinary `std::sync::mpsc` channel.

use std::fmt;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use polaris_protocol::{Header, frame};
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
    /// The WebSocket handshake did not complete.
    Handshake,
    /// The socket failed.
    Transport,
    /// The server asked for it, through [`Outbound::close`] or at shutdown.
    Requested,
}

/// Something that happened on a connection.
///
/// Delivered in order per connection. Every connection reports exactly one [`Self::Opened`] and, in
/// the end, exactly one [`Self::Closed`].
#[derive(Debug)]
pub enum ConnectionEvent {
    /// A client connected and finished its WebSocket handshake.
    Opened {
        /// Which connection.
        id: ConnectionId,
        /// Where from.
        remote: SocketAddr,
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
    /// The connection has closed.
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
    /// The packet could not be framed — a body over the frame ceiling.
    #[error("the packet cannot be framed: {0}")]
    Frame(#[from] frame::FrameError),
}

/// A handle for writing to one connection.
///
/// Cheap to clone and usable from any thread, so a room worker can write to a client it is holding
/// without reaching into the connection layer.
///
/// **Dropping every handle closes the connection.** A consumer that turns a session away, or whose
/// session is torn down, needs no separate close: letting the handle go is enough, and a connection
/// nobody can write to cannot be left holding a socket by accident.
#[derive(Debug, Clone)]
pub struct Outbound {
    id: ConnectionId,
    writes: mpsc::Sender<Vec<u8>>,
    closing: Arc<Notify>,
}

impl Outbound {
    pub(crate) fn new(
        id: ConnectionId,
        writes: mpsc::Sender<Vec<u8>>,
        closing: Arc<Notify>,
    ) -> Self {
        Self {
            id,
            writes,
            closing,
        }
    }

    /// Which connection this writes to.
    #[must_use]
    pub const fn id(&self) -> ConnectionId {
        self.id
    }

    /// Frames a packet and queues it.
    ///
    /// # Errors
    ///
    /// [`SendError::Frame`] if the body is over the frame ceiling, [`SendError::Closed`] if the
    /// connection has gone, or [`SendError::Backlogged`] if the client is too far behind — in which
    /// case the connection has also been asked to close.
    pub fn send(&self, header: Header, body: &[u8]) -> Result<(), SendError> {
        let mut framed = Vec::with_capacity(body.len() + 6);
        frame::encode_into(&mut framed, header, body)?;
        self.send_framed(framed)
    }

    /// Queues an already framed packet, for one that is built once and sent to many clients.
    ///
    /// # Errors
    ///
    /// As [`Outbound::send`], except that nothing is framed here so nothing can fail to frame.
    pub fn send_framed(&self, framed: Vec<u8>) -> Result<(), SendError> {
        match self.writes.try_send(framed) {
            Ok(()) => Ok(()),
            Err(mpsc::error::TrySendError::Closed(_)) => Err(SendError::Closed),
            Err(mpsc::error::TrySendError::Full(_)) => {
                // Asking to close here, rather than leaving it to the caller, is deliberate: a
                // caller that ignored the error would leave a wedged connection holding a session.
                self.closing.notify_one();
                Err(SendError::Backlogged)
            }
        }
    }

    /// Asks for the connection to be closed once what is already queued has gone out.
    pub fn close(&self) {
        self.closing.notify_one();
    }

    /// Whether the connection has gone.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.writes.is_closed()
    }
}
