//! One client's socket, from the handshake to the end.
//!
//! One task drives the rules of this crate over one connection and owns everything about it, so
//! like a room in the runtime it needs no locks: the only things that cross to another thread are
//! the write queue and the event channel.
//!
//! Nothing here waits for a client without a limit. One that opens a socket and says nothing, or
//! that stops reading what it is sent, would otherwise hold its place for ever.

use std::sync::mpsc::Sender;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use polaris_protocol::Packet;
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::http::StatusCode;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Bytes, Error, Message, handshake::server as handshake};

use crate::connection::{CloseReason, ConnectionEvent, ConnectionId, Outbound, Queue, Source};
use crate::keepalive::{Action, Keepalive};
use crate::policy::{self, CROSS_DOMAIN_POLICY, FirstByte};
use crate::rate_limit::{GlobalLimit, RateLimiter, UnixSeconds, Verdict};
use crate::server::ServerConfig;
use crate::stream::{Packets, Received};

/// Serves a client until it goes, telling `events` of everything it does.
pub(crate) async fn serve<E: From<ConnectionEvent>>(
    id: ConnectionId,
    stream: TcpStream,
    config: &ServerConfig,
    events: &Sender<E>,
) {
    let Some((socket, source)) = shake_hands(id, stream, config).await else {
        return;
    };
    let (outbound, queue) = Outbound::new(id, config.write_queue);
    let opened = ConnectionEvent::Opened {
        id,
        source,
        outbound,
    };
    if events.send(opened.into()).is_err() {
        return;
    }

    let mut conversation = Conversation::new(id, socket, queue, config, events);
    let reason = conversation.run().await;
    tracing::debug!(%id, ?reason, "closing");
    // Told now and not once the client has taken its leave, which is no concern of the session's.
    // It fails when whoever listened has gone, and then there is nobody left to tell.
    drop(events.send(ConnectionEvent::Closed { id, reason }.into()));

    let farewell = timeout(config.patience, conversation.take_leave(reason));
    if farewell.await.is_err() {
        tracing::debug!(%id, "the client did not take its leave in time");
    }
}

/// Completes the WebSocket handshake with a client the hotel is open to.
async fn shake_hands(
    id: ConnectionId,
    stream: TcpStream,
    config: &ServerConfig,
) -> Option<(WebSocketStream<TcpStream>, Source)> {
    // What a room says is small and has to arrive now, not once there is more to go with it.
    if let Err(error) = stream.set_nodelay(true) {
        tracing::debug!(%id, %error, "the socket will batch small packets");
    }
    let peer = stream.peer_addr().ok()?;
    let mut source = Source {
        peer,
        is_proxy: config.proxies.trust(peer.ip()),
        passed_on: None,
    };

    let mut limits = WebSocketConfig::default();
    limits.max_message_size = Some(config.max_message);
    limits.max_frame_size = Some(config.max_message);
    let admit = |request: &handshake::Request, response: handshake::Response| {
        let origin = request.headers().get("Origin");
        let origin = origin.and_then(|origin| origin.to_str().ok());
        if !config.origins.allow(origin) {
            tracing::warn!(%id, peer = %peer, ?origin, "a page the hotel is not open to");
            let mut refusal = handshake::ErrorResponse::new(Some("Origin forbidden".to_owned()));
            *refusal.status_mut() = StatusCode::FORBIDDEN;
            return Err(refusal);
        }
        source.passed_on = config.proxies.header().and_then(|name| {
            // A header sent twice is one list, and the client may have sent the first.
            let hops: Vec<&str> = request
                .headers()
                .get_all(name)
                .iter()
                .map(|value| value.to_str().unwrap_or("?"))
                .collect();
            config.proxies.passed_on_by(peer.ip(), &hops.join(","))
        });
        Ok(response)
    };

    let shaken = tokio_tungstenite::accept_hdr_async_with_config(stream, admit, Some(limits));
    match timeout(config.patience, shaken).await {
        Ok(Ok(socket)) => Some((socket, source)),
        Ok(Err(error)) => {
            tracing::debug!(%id, %error, "the handshake failed");
            None
        }
        Err(_) => {
            tracing::debug!(%id, "the handshake took too long");
            None
        }
    }
}

/// An open connection.
struct Conversation<'a, E> {
    id: ConnectionId,
    outgoing: SplitSink<WebSocketStream<TcpStream>, Message>,
    incoming: SplitStream<WebSocketStream<TcpStream>>,
    queue: Queue,
    packets: Packets,
    /// Whether the first byte has been looked at; see [`policy`].
    is_probed: bool,
    limiter: RateLimiter,
    keepalive: Option<Keepalive>,
    config: &'a ServerConfig,
    events: &'a Sender<E>,
}

impl<'a, E: From<ConnectionEvent>> Conversation<'a, E> {
    fn new(
        id: ConnectionId,
        socket: WebSocketStream<TcpStream>,
        queue: Queue,
        config: &'a ServerConfig,
        events: &'a Sender<E>,
    ) -> Self {
        let (outgoing, incoming) = socket.split();
        let keepalive = config
            .ping
            .as_ref()
            .map(|ping| Keepalive::started(Instant::now(), ping.config));
        Self {
            id,
            outgoing,
            incoming,
            queue,
            packets: Packets::new(),
            is_probed: false,
            limiter: RateLimiter::new(unix_now(), config.rate_limit),
            keepalive,
            config,
            events,
        }
    }

    /// Talks until there is a reason to stop, and says what it was. Nothing more can be queued then.
    async fn run(&mut self) -> CloseReason {
        loop {
            if let Err(reason) = self.next().await {
                self.queue.packets.close();
                return reason;
            }
        }
    }

    /// Waits for the next thing to happen and sees to it. `Err` is why the connection ends.
    async fn next(&mut self) -> Result<(), CloseReason> {
        let due = self
            .keepalive
            .as_ref()
            .map(|keepalive| tokio::time::Instant::from_std(keepalive.due()));

        tokio::select! {
            reason = self.queue.ending.asked() => Err(reason),
            () = deadline(due) => self.check_pulse().await,
            packet = self.queue.packets.recv() => match packet {
                Some(packet) => self.write(packet).await,
                // Every handle has gone, which may have been right after one asked to close.
                None => Err(self.queue.ending.reason()),
            },
            message = self.incoming.next() => match message {
                Some(Ok(Message::Binary(payload))) => self.hear(&payload).await,
                Some(Ok(Message::Close(_))) | None => Err(CloseReason::PeerClosed),
                // Pings and pongs are answered by the WebSocket layer itself, and this protocol
                // sends nothing as text; neither is a reason to drop a client.
                Some(Ok(_)) => Ok(()),
                Some(Err(error)) => Err(self.failed(&error)),
            },
        }
    }

    /// Pings the client, or gives up on it.
    async fn check_pulse(&mut self) -> Result<(), CloseReason> {
        let (Some(keepalive), Some(ping)) = (self.keepalive.as_mut(), self.config.ping.as_ref())
        else {
            return Ok(());
        };
        match keepalive.poll(Instant::now()) {
            Action::Nothing => Ok(()),
            Action::Close => Err(CloseReason::PongTimeout),
            Action::SendPing => self.write(ping.packet.clone()).await,
        }
    }

    /// Takes in what arrived, and passes on the packets that are whole.
    async fn hear(&mut self, payload: &[u8]) -> Result<(), CloseReason> {
        self.packets.push(payload);
        if !self.is_probed
            && let Some(first) = self.packets.first()
        {
            self.is_probed = true;
            if policy::classify(first) == FirstByte::PolicyRequest {
                self.write_message(Message::binary(CROSS_DOMAIN_POLICY))
                    .await?;
                return Err(CloseReason::PolicyRequest);
            }
        }

        loop {
            match self.packets.pop() {
                Ok(Some(packet)) => self.pass_on(packet)?,
                Ok(None) => return Ok(()),
                Err(error) => {
                    tracing::debug!(id = %self.id, %error, "not a packet stream");
                    return Err(CloseReason::MalformedStream);
                }
            }
        }
    }

    /// Hands a packet to whoever listens, unless the client has sent too many.
    fn pass_on(&mut self, packet: Received) -> Result<(), CloseReason> {
        // The keepalive sees a pong before the rate limiter can drop it, exactly as the handler
        // order in the reference pipeline has it. It matters: were it the other way round, a client
        // being rate limited would also be hung up on for silence, and the reason in the log would
        // be the wrong one.
        if let (Some(keepalive), Some(ping)) = (self.keepalive.as_mut(), self.config.ping.as_ref())
            && packet.header == ping.pong
            && let Some(round_trip) = keepalive.pong(Instant::now())
        {
            self.tell(ConnectionEvent::Latency {
                id: self.id,
                round_trip,
            })?;
        }

        let exemption = if self.config.exempt_from_global.contains(&packet.header) {
            GlobalLimit::Exempt
        } else {
            GlobalLimit::Enforced
        };
        match self.limiter.admit(packet.header, unix_now(), exemption) {
            Verdict::Accept => self.tell(ConnectionEvent::Packet {
                id: self.id,
                header: packet.header,
                body: packet.body,
            }),
            Verdict::Drop => Ok(()),
            Verdict::Close => Err(CloseReason::RateLimited),
        }
    }

    fn tell(&self, event: ConnectionEvent) -> Result<(), CloseReason> {
        self.events
            .send(event.into())
            .map_err(|_| CloseReason::Abandoned)
    }

    async fn write(&mut self, packet: Packet) -> Result<(), CloseReason> {
        self.write_message(Message::Binary(Bytes::from_owner(packet)))
            .await
    }

    /// Writes to the socket, for as long as a client that reads at all could need.
    async fn write_message(&mut self, message: Message) -> Result<(), CloseReason> {
        match timeout(self.config.patience, self.outgoing.send(message)).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(error)) => Err(self.failed(&error)),
            Err(_) => Err(CloseReason::Backlogged),
        }
    }

    fn failed(&self, error: &Error) -> CloseReason {
        tracing::debug!(id = %self.id, %error, "the socket failed");
        CloseReason::Transport
    }

    /// Ends the connection as the reason asks for: with what was still to be said when the server
    /// closed it, with a word on why when the client can hear one, and otherwise at once.
    async fn take_leave(mut self, reason: CloseReason) {
        if reason == CloseReason::PeerClosed {
            // Answers the goodbye.
            drop(self.outgoing.close().await);
        }
        if reason == CloseReason::Requested {
            while let Some(packet) = self.queue.packets.recv().await {
                if self.write(packet).await.is_err() {
                    return;
                }
            }
        }
        let Some(code) = close_code(reason) else {
            return;
        };
        let frame = CloseFrame {
            code,
            reason: "".into(),
        };
        if self
            .outgoing
            .send(Message::Close(Some(frame)))
            .await
            .is_ok()
        {
            // Closing a socket with something unread in it throws away what is still on its way out,
            // so the client's own goodbye is waited for.
            while let Some(Ok(_)) = self.incoming.next().await {}
        }
    }
}

/// What a client is told a connection ended for, or `None` when it cannot hear it or knows.
///
/// The client the hotel serves stays away after a normal end and tries to come back after any other,
/// so only an end the server meant to be the last is a normal one.
const fn close_code(reason: CloseReason) -> Option<CloseCode> {
    match reason {
        CloseReason::Requested | CloseReason::PolicyRequest => Some(CloseCode::Normal),
        CloseReason::Abandoned => Some(CloseCode::Away),
        CloseReason::RateLimited => Some(CloseCode::Policy),
        CloseReason::MalformedStream => Some(CloseCode::Protocol),
        CloseReason::PeerClosed
        | CloseReason::PongTimeout
        | CloseReason::Backlogged
        | CloseReason::Transport => None,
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
