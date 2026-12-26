//! The listener and the per-connection loop.
//!
//! One task per connection drives the rules in [`crate::policy`], [`crate::rate_limit`],
//! [`crate::keepalive`] and [`crate::stream`] over a real socket. The task owns everything about
//! its connection, so like a room in the runtime it needs no locks: the only things that cross a
//! thread boundary are the write queue and the event channel.

use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use polaris_protocol::Header;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, mpsc};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

use crate::connection::{CloseReason, ConnectionEvent, ConnectionId, Outbound};
use crate::keepalive::{Action, Keepalive, KeepaliveConfig};
use crate::policy::{self, CROSS_DOMAIN_POLICY};
use crate::rate_limit::{GlobalLimit, RateLimitConfig, RateLimiter, UnixSeconds, Verdict};
use crate::stream::Packets;

/// The largest WebSocket message the server will accept, from the reference implementation's
/// `MAX_FRAME_SIZE`.
///
/// Deliberately above the game frame ceiling: the WebSocket layer must be able to carry a maximal
/// frame, and refusing one here would refuse it before the framing layer could give a clear reason.
pub const MAX_WEBSOCKET_MESSAGE: usize = 500_000;

/// How to ping a quiet connection.
///
/// What a ping looks like and which packet answers it is game knowledge, so the game layer supplies
/// both and this crate only decides when.
#[derive(Debug, Clone)]
pub struct Ping {
    /// A framed ping packet, built once and sent to every connection.
    pub frame: Arc<Vec<u8>>,
    /// The packet a client answers with.
    pub pong: Header,
    /// How often to ping, and how long to wait.
    pub config: KeepaliveConfig,
}

/// What the server enforces on every connection.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// The largest WebSocket message accepted.
    pub max_message: usize,
    /// The packet rate limits.
    pub rate_limit: RateLimitConfig,
    /// Headers exempt from the global rate limit — the room-entry burst. See [`GlobalLimit`].
    pub exempt_from_global: Arc<HashSet<Header>>,
    /// How to ping, or `None` to let a quiet connection stay open for ever.
    pub ping: Option<Ping>,
    /// How many packets may be queued for one client before it counts as unable to keep up.
    pub write_queue: usize,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            max_message: MAX_WEBSOCKET_MESSAGE,
            rate_limit: RateLimitConfig::default(),
            exempt_from_global: Arc::new(HashSet::new()),
            ping: None,
            write_queue: 256,
        }
    }
}

/// Accepts connections until the listener fails or the consumer goes away.
///
/// Each connection is served by its own task, so one slow client cannot hold up the accept loop.
/// Returns when the event channel's receiver is dropped — the consumer has stopped listening, so
/// there is nothing left to serve.
///
/// # Errors
///
/// Propagates a failure of the listener itself. A failure of one connection closes that connection
/// and is reported as a [`ConnectionEvent::Closed`]; it does not stop the server.
pub async fn serve(
    listener: TcpListener,
    config: ServerConfig,
    events: Sender<ConnectionEvent>,
) -> std::io::Result<()> {
    let next_id = AtomicU64::new(1);

    loop {
        let (stream, remote) = match listener.accept().await {
            Ok(accepted) => accepted,
            // A connection that fails between the queue and accept() is the client's business, not
            // a reason to stop the hotel.
            Err(error) if is_transient(&error) => {
                tracing::debug!(%error, "a connection failed before it was accepted");
                continue;
            }
            Err(error) => return Err(error),
        };

        let id = ConnectionId::new(next_id.fetch_add(1, Ordering::Relaxed));
        let config = config.clone();
        let events = events.clone();

        tokio::spawn(async move {
            let reason = connection(id, stream, remote, &config, &events).await;
            // A failed send means the consumer has gone; there is no one left to tell.
            drop(events.send(ConnectionEvent::Closed { id, reason }));
            tracing::debug!(%id, ?reason, "closed");
        });
    }
}

/// Whether an accept failure is about one connection rather than the listener.
fn is_transient(error: &std::io::Error) -> bool {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionReset, Interrupted};
    matches!(
        error.kind(),
        ConnectionAborted | ConnectionReset | Interrupted
    )
}

/// Serves one connection until it ends, and says why it ended.
#[allow(
    clippy::too_many_lines,
    reason = "the connection's whole lifecycle reads better in one place than split across helpers \
              that would each need the same six pieces of state"
)]
async fn connection(
    id: ConnectionId,
    stream: TcpStream,
    remote: SocketAddr,
    config: &ServerConfig,
    events: &Sender<ConnectionEvent>,
) -> CloseReason {
    let mut ws_config = WebSocketConfig::default();
    ws_config.max_message_size = Some(config.max_message);
    ws_config.max_frame_size = Some(config.max_message);

    let websocket = match tokio_tungstenite::accept_async_with_config(stream, Some(ws_config)).await
    {
        Ok(websocket) => websocket,
        Err(error) => {
            tracing::debug!(%id, %error, "the handshake failed");
            return CloseReason::Handshake;
        }
    };

    let (mut sink, mut source) = websocket.split();
    let (writes_tx, mut writes) = mpsc::channel(config.write_queue);
    let closing = Arc::new(Notify::new());
    let outbound = Outbound::new(id, writes_tx, Arc::clone(&closing));

    if events
        .send(ConnectionEvent::Opened {
            id,
            remote,
            outbound,
        })
        .is_err()
    {
        return CloseReason::Requested;
    }

    let mut packets = Packets::new();
    let mut limiter = RateLimiter::new(unix_now(), config.rate_limit);
    let mut keepalive = config
        .ping
        .as_ref()
        .map(|ping| Keepalive::started(Instant::now(), ping.config));
    let mut probed = false;

    loop {
        let due = keepalive
            .as_ref()
            .map(|keepalive| tokio::time::Instant::from_std(keepalive.due()));

        tokio::select! {
            () = closing.notified() => return CloseReason::Requested,

            () = deadline(due) => {
                let (Some(tracker), Some(ping)) = (keepalive.as_mut(), config.ping.as_ref()) else {
                    continue;
                };
                match tracker.poll(Instant::now()) {
                    Action::Nothing => {}
                    Action::Close => return CloseReason::PongTimeout,
                    Action::SendPing => {
                        if sink.send(Message::binary(ping.frame.as_slice().to_vec())).await.is_err() {
                            return CloseReason::Transport;
                        }
                    }
                }
            }

            queued = writes.recv() => {
                let Some(framed) = queued else {
                    // Every handle to this connection has gone.
                    return CloseReason::Requested;
                };
                if sink.send(Message::binary(framed)).await.is_err() {
                    return CloseReason::Transport;
                }
            }

            incoming = source.next() => {
                let payload = match incoming {
                    Some(Ok(Message::Binary(payload))) => payload,
                    Some(Ok(Message::Close(_))) | None => return CloseReason::PeerClosed,
                    // Pings and pongs are answered by the WebSocket layer itself, and this protocol
                    // sends nothing as text; neither is a reason to drop a client.
                    Some(Ok(_)) => continue,
                    Some(Err(error)) => {
                        tracing::debug!(%id, %error, "the socket failed");
                        return CloseReason::Transport;
                    }
                };

                packets.push(payload.as_ref());

                if !probed {
                    probed = true;
                    if packets.first() == Some(b'<') {
                        debug_assert_eq!(policy::classify(b'<'), policy::FirstByte::PolicyRequest);
                        drop(sink.send(Message::binary(CROSS_DOMAIN_POLICY)).await);
                        drop(sink.close().await);
                        return CloseReason::PolicyRequest;
                    }
                }

                loop {
                    let packet = match packets.pop() {
                        Ok(Some(packet)) => packet,
                        Ok(None) => break,
                        Err(error) => {
                            tracing::debug!(%id, %error, "not a packet stream");
                            return CloseReason::MalformedStream;
                        }
                    };

                    // The keepalive sees a pong before the rate limiter can drop it, exactly as the
                    // handler order in the reference pipeline has it. It matters: were it the other
                    // way round, a client being rate limited would also be hung up on for silence,
                    // and the reason in the log would be the wrong one.
                    if let (Some(tracker), Some(ping)) = (keepalive.as_mut(), config.ping.as_ref())
                        && packet.header == ping.pong
                        && let Some(round_trip) = tracker.pong(Instant::now())
                        && events.send(ConnectionEvent::Latency { id, round_trip }).is_err()
                    {
                        return CloseReason::Requested;
                    }

                    let exemption = if config.exempt_from_global.contains(&packet.header) {
                        GlobalLimit::Exempt
                    } else {
                        GlobalLimit::Enforced
                    };

                    match limiter.admit(packet.header, unix_now(), exemption) {
                        Verdict::Accept => {}
                        Verdict::Drop => continue,
                        Verdict::Close => return CloseReason::RateLimited,
                    }

                    let event = ConnectionEvent::Packet {
                        id,
                        header: packet.header,
                        body: packet.body,
                    };
                    if events.send(event).is_err() {
                        return CloseReason::Requested;
                    }
                }
            }
        }
    }
}

/// Sleeps until an instant, or for ever when there is nothing to wait for.
async fn deadline(at: Option<tokio::time::Instant>) {
    match at {
        Some(at) => tokio::time::sleep_until(at).await,
        None => std::future::pending().await,
    }
}

/// Whole seconds since the Unix epoch, as the rate limiter counts time.
fn unix_now() -> UnixSeconds {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        });
    UnixSeconds(seconds)
}
