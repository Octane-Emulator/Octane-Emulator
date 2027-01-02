//! One client's socket, from the handshake to the end.
//!
//! One task drives the rules of this crate over one connection and owns everything about it, so
//! like a room in the runtime it needs no locks: the only things that cross to another thread are
//! the write queue and the event channel.
//!
//! Nothing here waits for a client without a limit. One that opens a socket and says nothing, or
//! that stops reading what it is sent, would otherwise hold its place for ever.

use std::net::SocketAddr;
use std::sync::mpsc::Sender;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use octane_protocol::{Packet, Spelled};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::watch;
use tokio::time::error::Elapsed;
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::http::{HeaderValue, StatusCode};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Bytes, Error, Message, handshake::server as handshake};

use crate::caller::Callers;
use crate::cipher::{Cipher, Half, PER_WAY};
use crate::connection::{
    AT_ONCE, CloseReason, ConnectionEvent, ConnectionId, Outbound, Queue, Source,
};
use crate::keepalive::{Action, Keepalive};
use crate::policy::{self, CROSS_DOMAIN_POLICY, FirstByte};
use crate::rate_limit::{GlobalLimit, RateLimiter, UnixSeconds, Verdict};
use crate::server::ServerConfig;
use crate::stream::{Packets, Received};
use crate::traffic::FRAME;
use crate::web::{Head, Line, Manner, WebReply};
use crate::wire::Wire;

/// Serves a client until it goes, telling `events` of everything it does.
pub(crate) async fn serve<E: From<ConnectionEvent>>(
    id: ConnectionId,
    stream: TcpStream,
    config: &ServerConfig,
    events: &Sender<E>,
    (is_closing, callers): (watch::Receiver<bool>, Callers),
) {
    let Some((mut socket, source, is_per_way)) =
        shake_hands(id, stream, config, (is_closing, callers)).await
    else {
        return;
    };
    let cipher = if config.sealing.is_some() {
        // Nothing is told of it yet, so there is nobody to tell when it comes to nothing.
        let agreed = timeout(config.web_patience, agree(&mut socket, is_per_way, config));
        let Some(cipher) = agreed.await.ok().flatten() else {
            tracing::debug!(%id, "no key was agreed on");
            return;
        };
        Some(cipher)
    } else {
        None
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

    let mut conversation = Conversation::new(id, (socket, cipher), queue, config, events);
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

/// Answers whatever a web page asks, until the connection is to be a game connection.
///
/// Nobody else waits for this one, so it ends when the server closes, unless it is being answered.
async fn shake_hands(
    id: ConnectionId,
    stream: TcpStream,
    config: &ServerConfig,
    (mut is_closing, callers): (watch::Receiver<bool>, Callers),
) -> Option<(WebSocketStream<Wire>, Source, bool)> {
    // What a room says is small and has to arrive now, not once there is more to go with it.
    if let Err(error) = stream.set_nodelay(true) {
        tracing::debug!(%id, %error, "the socket will batch small packets");
    }
    let peer = stream.peer_addr().ok()?;
    // Counted until it is the game's, which has a limit of its own, or is over.
    let is_counted = config.web_per_address > 0 && !config.proxies.trust(peer.ip());
    let _call = if is_counted {
        let Some(call) = callers.let_in(peer.ip(), config.web_per_address) else {
            tracing::debug!(%id, address = %peer.ip(), "somebody has too many connections already");
            return None;
        };
        Some(call)
    } else {
        None
    };
    let wire = Wire::over(stream, config.certificate.as_ref());
    let wire = match timeout(config.patience, wire).await.ok()? {
        Ok(wire) => wire,
        Err(error) => {
            tracing::debug!(%id, %error, "the client does not go on with TLS");
            return None;
        }
    };
    let mut line = Line::new(wire);
    let mut patience = config.patience;
    loop {
        let head = tokio::select! {
            head = timeout(patience, line.head()) => head,
            _ = is_closing.wait_for(|is_closing| *is_closing) => return None,
        };
        let Ok(Some(head)) = head else {
            tracing::debug!(%id, "nothing was asked, or nothing that makes sense");
            return None;
        };
        let source = source(peer, &head, config);
        if head.asks_for_the_game() {
            let upgraded = timeout(config.patience, upgrade(id, line, &head, config));
            let socket = upgraded.await.ok().flatten()?;
            return Some((socket, source, asks_per_way(&head)));
        }
        if !answer(&mut line, head, source, config).await? {
            return None;
        }
        patience = config.web_patience;
    }
}

/// Whether a client wants a key for each way.
fn asks_per_way(head: &Head) -> bool {
    let asked = head.headers.get("sec-websocket-protocol");
    let asked = asked.and_then(|asked| asked.to_str().ok());
    asked.is_some_and(|asked| asked.split(',').any(|one| one.trim() == PER_WAY))
}

/// Agrees on a key with a client, before anything else is said. `None` if that comes to nothing.
async fn agree(
    socket: &mut WebSocketStream<Wire>,
    is_per_way: bool,
    config: &ServerConfig,
) -> Option<Cipher> {
    let half = Half::make()?;
    let sealing = config.sealing.as_ref()?;
    let hello = half.hello(sealing.signs_with.as_deref())?;
    socket.send(Message::binary(hello)).await.ok()?;
    loop {
        match socket.next().await?.ok()? {
            Message::Binary(answer) => return half.agree(&answer, is_per_way),
            Message::Close(_) => return None,
            _ => {}
        }
    }
}

/// Where a request comes from.
fn source(peer: SocketAddr, head: &Head, config: &ServerConfig) -> Source {
    let passed_on = config.proxies.header().and_then(|name| {
        // A header sent twice is one list, and the client may have sent the first.
        let hops: Vec<&str> = head
            .headers
            .get_all(name)
            .iter()
            .map(|value| value.to_str().unwrap_or("?"))
            .collect();
        config.proxies.passed_on_by(peer.ip(), &hops.join(","))
    });
    Source {
        peer,
        is_proxy: config.proxies.trust(peer.ip()),
        passed_on,
    }
}

/// Answers a web page. Says whether it may ask something else.
async fn answer(
    line: &mut Line,
    head: Head,
    source: Source,
    config: &ServerConfig,
) -> Option<bool> {
    let web = config.web.as_ref()?;
    let mut manner = Manner::of(&head, &config.origins);
    manner.is_plain = web.speaks_for_itself(&head);
    let body = timeout(config.web_patience, line.body(&head));
    let bare = |status: StatusCode| WebReply {
        status: status.as_u16(),
        headers: Vec::new(),
        body: Vec::new(),
    };
    let reply = match body.await.ok()?? {
        Err(status) => {
            manner.goes_on = false;
            bare(status)
        }
        // A browser that asks whether it may ask.
        Ok(_) if head.method == "OPTIONS" && !manner.is_plain => {
            manner.goes_on = false;
            bare(StatusCode::NO_CONTENT)
        }
        Ok(body) => {
            let address = source.passed_on.unwrap_or_else(|| source.peer.ip());
            let mut request = head.into_request(address.to_canonical(), body);
            request.peer = source.peer.ip().to_canonical();
            request.has_tls = matches!(line.stream, Wire::Tls(_));
            web.answer(request, config.patience).await
        }
    };
    timeout(config.patience, line.reply(&reply, &manner))
        .await
        .ok()??;
    Some(manner.goes_on)
}

/// Turns a connection into a game connection, for a page the hotel is open to.
async fn upgrade(
    id: ConnectionId,
    mut line: Line,
    head: &Head,
    config: &ServerConfig,
) -> Option<WebSocketStream<Wire>> {
    let mut request = handshake::Request::new(());
    request.method_mut().clone_from(&head.method.parse().ok()?);
    *request.uri_mut() = head.target.parse().ok()?;
    request.headers_mut().clone_from(&head.headers);

    let origin = head.headers.get("origin");
    let origin = origin.and_then(|origin| origin.to_str().ok());
    let is_welcome = config.origins.allow(origin);
    let mut answer = Vec::new();
    if is_welcome {
        let mut response = handshake::create_response(&request)
            .inspect_err(|error| tracing::debug!(%id, %error, "the handshake failed"))
            .ok()?;
        // It is told so whether or not anything is sealed, as it was by the emulator.
        if asks_per_way(head) {
            let answer = HeaderValue::from_static(PER_WAY);
            response
                .headers_mut()
                .insert("sec-websocket-protocol", answer);
        }
        handshake::write_response(&mut answer, &response).ok()?;
    } else {
        tracing::warn!(%id, ?origin, "a page the hotel is not open to");
        answer.extend_from_slice(
            b"HTTP/1.1 403 Forbidden\r\nVary: Origin\r\nConnection: close\r\n\
              Content-Length: 16\r\n\r\nOrigin forbidden",
        );
    }
    line.stream.write_all(&answer).await.ok()?;
    line.stream.flush().await.ok()?;
    if !is_welcome {
        return None;
    }

    let mut limits = WebSocketConfig::default();
    limits.max_message_size = Some(config.max_message);
    limits.max_frame_size = Some(config.max_message);
    let (stream, unused) = (line.stream, line.unused);
    Some(WebSocketStream::from_partially_read(stream, unused, Role::Server, Some(limits)).await)
}

/// An open connection.
struct Conversation<'a, E> {
    id: ConnectionId,
    outgoing: SplitSink<WebSocketStream<Wire>, Message>,
    incoming: SplitStream<WebSocketStream<Wire>>,
    /// What everything is sealed with, if it is.
    cipher: Option<Cipher>,
    queue: Queue,
    /// What has been taken out of it to go out next.
    leaving: Vec<Packet>,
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
        (socket, cipher): (WebSocketStream<Wire>, Option<Cipher>),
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
            cipher,
            queue,
            leaving: Vec::new(),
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
            more = self.queue.packets.recv_many(&mut self.leaving, AT_ONCE) => if more > 0 {
                self.write_waiting().await
            } else {
                // Every handle has gone, which may have been right after one asked to close.
                Err(self.queue.ending.reason())
            },
            message = self.incoming.next() => match message {
                Some(Ok(Message::Binary(payload))) => match self.cipher.as_mut() {
                    None => self.hear(&payload).await,
                    Some(cipher) => {
                        let opened = cipher.open(&payload).ok_or(CloseReason::BadSeal)?;
                        self.hear(&opened).await
                    }
                },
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
            Action::SendPing => {
                self.write(ping.packet.clone()).await?;
                self.flush().await
            }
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
                self.write_bytes(Bytes::from_static(CROSS_DOMAIN_POLICY))
                    .await?;
                self.flush().await?;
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
            Verdict::Accept => {
                self.config.traffic.came(packet.body.len());
                self.tell(ConnectionEvent::Packet {
                    id: self.id,
                    header: packet.header,
                    body: packet.body,
                    at: Instant::now(),
                })
            }
            Verdict::Drop => Ok(()),
            Verdict::Close => Err(CloseReason::RateLimited),
        }
    }

    fn tell(&self, event: ConnectionEvent) -> Result<(), CloseReason> {
        self.events
            .send(event.into())
            .map_err(|_| CloseReason::Abandoned)
    }

    /// Writes what has been taken out of the queue, and hands it to the client all at once: each time that is done costs
    /// more than what is in most packets.
    async fn write_waiting(&mut self) -> Result<(), CloseReason> {
        self.queue.let_go(&self.leaving);
        let mut leaving = std::mem::take(&mut self.leaving);
        for packet in leaving.drain(..) {
            self.write(packet).await?;
        }
        self.leaving = leaving;
        self.flush().await
    }

    async fn write(&mut self, packet: Packet) -> Result<(), CloseReason> {
        let header = packet.header();
        let shown = if self.config.secret.contains(&header) {
            None
        } else {
            packet.frame().get(FRAME..)
        };
        tracing::trace!(
            target: "packets",
            to = self.id.get(),
            header = header.get(),
            body = %Spelled(shown.unwrap_or(b"<a secret>")),
            "sent"
        );
        let bytes = Bytes::from_owner(packet);
        self.config.traffic.went(bytes.len());
        self.write_bytes(bytes).await
    }

    /// Seals something, if everything is, and writes it.
    async fn write_bytes(&mut self, bytes: Bytes) -> Result<(), CloseReason> {
        let bytes = match self.cipher.as_mut() {
            None => bytes,
            Some(cipher) => cipher.seal(&bytes).ok_or(CloseReason::BadSeal)?.into(),
        };
        self.write_message(Message::Binary(bytes)).await
    }

    /// Writes something that goes out with the next [flush](Self::flush), or before if it is a lot.
    async fn write_message(&mut self, message: Message) -> Result<(), CloseReason> {
        let written = timeout(self.config.patience, self.outgoing.feed(message)).await;
        self.went(written)
    }

    /// Has the client get what is written.
    async fn flush(&mut self) -> Result<(), CloseReason> {
        let flushed = timeout(self.config.patience, self.outgoing.flush()).await;
        self.went(flushed)
    }

    /// Whether something has gone out within as long as a client that reads at all could need.
    fn went(&self, written: Result<Result<(), Error>, Elapsed>) -> Result<(), CloseReason> {
        match written {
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
            while self
                .queue
                .packets
                .recv_many(&mut self.leaving, AT_ONCE)
                .await
                > 0
            {
                if self.write_waiting().await.is_err() {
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
        | CloseReason::BadSeal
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
