//! The connection layer over a real socket: a real WebSocket client against a real listener.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use octane_net::{
    Answers, CROSS_DOMAIN_POLICY, CloseReason, ConnectionEvent, KeepaliveConfig, Origins, Ping,
    Proxies, RateLimitConfig, Sealing, SendError, ServerConfig, SigningKey, Source, Web, WebReply,
    WebRequest, serve,
};
use octane_protocol::{Header, Packet, PacketWriter, frame};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::agreement::{self, ECDH_P256, EphemeralPrivateKey, agree_ephemeral};
use ring::digest::{SHA256, digest};
use ring::hkdf::{HKDF_SHA256, Salt};
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Encodes a packet as a client would send it.
fn framed(header: u16, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    frame::encode_into(&mut out, Header::new(header), body).expect("the body fits");
    out
}

/// A packet as the server sends one.
fn sealed(header: u16, body: &[u8]) -> Packet {
    let mut writer = PacketWriter::new(Header::new(header));
    writer.write_raw(body);
    Packet::seal(writer).expect("the body fits")
}

/// Settings for clients that, unlike a browser, name no page they come from.
fn config() -> ServerConfig {
    ServerConfig {
        origins: Origins::parse("*"),
        ..ServerConfig::default()
    }
}

/// A running server on a port the operating system chose.
struct Harness {
    addr: SocketAddr,
    events: Receiver<ConnectionEvent>,
    shutdown: oneshot::Sender<()>,
    server: tokio::task::JoinHandle<()>,
}

impl Harness {
    async fn start(config: ServerConfig) -> Self {
        Self::start_at(([127, 0, 0, 1], 0).into(), config).await
    }

    async fn start_at(address: SocketAddr, config: ServerConfig) -> Self {
        let listener = TcpListener::bind(address).await.expect("a free port");
        let addr = listener.local_addr().expect("a local address");
        let (sender, events) = channel();
        let (shutdown, asked) = oneshot::channel();
        let server = tokio::spawn(serve(listener, config, sender, async {
            drop(asked.await);
        }));

        Self {
            addr,
            events,
            shutdown,
            server,
        }
    }

    /// Tries to open a connection with these headers, and says whether the server let it.
    async fn try_connect(&self, headers: &[(&'static str, &str)]) -> Result<Client, u16> {
        let mut request = format!("ws://{}", self.addr)
            .into_client_request()
            .expect("a request");
        for (name, value) in headers {
            request
                .headers_mut()
                .append(*name, value.parse().expect("a header"));
        }
        match connect_async(request).await {
            Ok((client, _)) => Ok(client),
            Err(tokio_tungstenite::tungstenite::Error::Http(answer)) => {
                Err(answer.status().as_u16())
            }
            Err(error) => panic!("neither let in nor refused: {error}"),
        }
    }

    async fn connect(&self) -> Client {
        let (client, _) = connect_async(format!("ws://{}", self.addr))
            .await
            .expect("the handshake succeeds");
        client
    }

    /// The next event, or a failure rather than a hung test.
    fn next(&self) -> ConnectionEvent {
        self.events
            .recv_timeout(Duration::from_secs(5))
            .expect("an event within five seconds")
    }
}

/// Reads the next binary message the server sent.
async fn next_binary(client: &mut Client) -> Vec<u8> {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), client.next())
            .await
            .expect("a message within five seconds")
            .expect("the stream is open")
            .expect("a readable message");
        if let Message::Binary(payload) = message {
            return payload.as_ref().to_vec();
        }
    }
}

/// Everything the server still sends, and the code it closes with, if it says one.
async fn goodbye(client: &mut Client) -> (Vec<Vec<u8>>, Option<CloseCode>) {
    let mut last_words = Vec::new();
    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), client.next())
            .await
            .expect("a message within five seconds");
        match message {
            Some(Ok(Message::Binary(payload))) => last_words.push(payload.as_ref().to_vec()),
            Some(Ok(Message::Close(frame))) => return (last_words, frame.map(|f| f.code)),
            Some(Ok(_)) => {}
            Some(Err(_)) | None => return (last_words, None),
        }
    }
}

fn source(event: ConnectionEvent) -> Source {
    match event {
        ConnectionEvent::Opened { source, .. } => source,
        other => panic!("expected the connection to open, got {other:?}"),
    }
}

fn opened(event: ConnectionEvent) -> octane_net::Outbound {
    match event {
        ConnectionEvent::Opened { outbound, .. } => outbound,
        other => panic!("expected the connection to open, got {other:?}"),
    }
}

fn packet(event: ConnectionEvent) -> (Header, Vec<u8>) {
    match event {
        ConnectionEvent::Packet { header, body, .. } => (header, body),
        other => panic!("expected a packet, got {other:?}"),
    }
}

fn closed(event: ConnectionEvent) -> CloseReason {
    match event {
        ConnectionEvent::Closed { reason, .. } => reason,
        other => panic!("expected the connection to close, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_connects_and_its_packets_arrive() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;

    let outbound = opened(harness.next());
    client
        .send(Message::binary(framed(4000, b"hello")))
        .await
        .expect("sent");

    assert_eq!(
        packet(harness.next()),
        (Header::new(4000), b"hello".to_vec())
    );
    assert_eq!(outbound.id().get(), 1, "connections are numbered from one");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_server_writes_back_exactly_what_it_was_given() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let outbound = opened(harness.next());

    outbound.send(&sealed(2, b"to the client")).expect("queued");

    assert_eq!(next_binary(&mut client).await, framed(2, b"to the client"));
}

/// A packet split across WebSocket messages must still arrive whole — the case a reader that
/// assumes one message is one packet gets wrong.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_packet_split_across_messages_arrives_whole() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    let whole = framed(4000, b"split across two websocket messages");
    let (head, tail) = whole.split_at(7);
    client
        .send(Message::binary(head.to_vec()))
        .await
        .expect("sent");
    client
        .send(Message::binary(tail.to_vec()))
        .await
        .expect("sent");

    assert_eq!(
        packet(harness.next()),
        (
            Header::new(4000),
            b"split across two websocket messages".to_vec()
        )
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn several_packets_in_one_message_all_arrive_in_order() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    let mut batch = framed(1, b"first");
    batch.extend_from_slice(&framed(2, b"second"));
    batch.extend_from_slice(&framed(3, b"third"));
    client.send(Message::binary(batch)).await.expect("sent");

    assert_eq!(packet(harness.next()), (Header::new(1), b"first".to_vec()));
    assert_eq!(packet(harness.next()), (Header::new(2), b"second".to_vec()));
    assert_eq!(packet(harness.next()), (Header::new(3), b"third".to_vec()));
}

/// The legacy path: a Flash client asks for a cross-domain policy and gets one, then the
/// connection ends.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_policy_request_is_answered_and_the_connection_closed() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    client
        .send(Message::binary(b"<policy-file-request/>\0".to_vec()))
        .await
        .expect("sent");

    assert_eq!(next_binary(&mut client).await, CROSS_DOMAIN_POLICY);
    assert_eq!(closed(harness.next()), CloseReason::PolicyRequest);
}

/// A stream that is not a packet stream cannot be resynchronised, so the connection ends rather
/// than guessing where the next frame starts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_malformed_stream_ends_the_connection() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    let announced = u32::try_from(frame::MAX_FRAME_LENGTH).expect("fits") + 1;
    client
        .send(Message::binary(announced.to_be_bytes().to_vec()))
        .await
        .expect("sent");

    assert_eq!(closed(harness.next()), CloseReason::MalformedStream);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_flooding_client_is_hung_up_on() {
    let limits = ServerConfig {
        rate_limit: RateLimitConfig {
            per_kind: 2,
            global: u32::MAX,
            window_seconds: 10,
            disconnect_after: 1,
        },
        ..config()
    };
    let harness = Harness::start(limits).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    let mut flood = Vec::new();
    for _ in 0..8 {
        flood.extend_from_slice(&framed(100, b"again"));
    }
    client.send(Message::binary(flood)).await.expect("sent");

    // Three of a kind pass when the per-kind limit is two, then the drops start.
    for _ in 0..3 {
        assert_eq!(packet(harness.next()).0, Header::new(100));
    }
    assert_eq!(closed(harness.next()), CloseReason::RateLimited);
}

/// A packet the game layer exempts survives a client that is over its global allowance — the
/// room-entry case the exemption exists for.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_exempt_packet_survives_the_global_limit() {
    let exempt = Header::new(2312);
    let limits = ServerConfig {
        rate_limit: RateLimitConfig {
            per_kind: u32::MAX,
            global: 3,
            window_seconds: 10,
            disconnect_after: 0,
        },
        exempt_from_global: Arc::new(HashSet::from([exempt])),
        ..config()
    };
    let harness = Harness::start(limits).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    let mut batch = Vec::new();
    for _ in 0..6 {
        batch.extend_from_slice(&framed(100, b"noise"));
    }
    batch.extend_from_slice(&framed(2312, b"load the room"));
    client.send(Message::binary(batch)).await.expect("sent");

    // Four of the noise packets pass the global limit of three, then it bites; the exempt packet
    // still gets through behind them.
    for _ in 0..4 {
        assert_eq!(packet(harness.next()).0, Header::new(100));
    }
    assert_eq!(
        packet(harness.next()),
        (exempt, b"load the room".to_vec()),
        "room entry must not be swallowed by a burst"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_quiet_client_is_pinged_and_then_hung_up_on() {
    let pong = Header::new(2999);
    let limits = ServerConfig {
        ping: Some(Ping {
            packet: sealed(3928, b""),
            pong,
            config: KeepaliveConfig {
                ping_every: Duration::from_millis(100),
                pong_timeout: Duration::from_millis(260),
            },
        }),
        ..config()
    };
    let harness = Harness::start(limits).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    assert_eq!(next_binary(&mut client).await, framed(3928, b""));
    assert_eq!(closed(harness.next()), CloseReason::PongTimeout);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn answering_a_ping_reports_the_latency_and_keeps_the_connection() {
    let pong = Header::new(2999);
    let limits = ServerConfig {
        ping: Some(Ping {
            packet: sealed(3928, b""),
            pong,
            config: KeepaliveConfig {
                ping_every: Duration::from_millis(100),
                pong_timeout: Duration::from_millis(5_000),
            },
        }),
        ..config()
    };
    let harness = Harness::start(limits).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    assert_eq!(next_binary(&mut client).await, framed(3928, b""));
    client
        .send(Message::binary(framed(2999, b"")))
        .await
        .expect("sent");

    match harness.next() {
        ConnectionEvent::Latency { round_trip, .. } => {
            assert!(round_trip < Duration::from_secs(5), "{round_trip:?}");
        }
        other => panic!("expected a latency report, got {other:?}"),
    }

    // The pong goes on to the game layer too, as it does in the reference pipeline.
    assert_eq!(packet(harness.next()), (pong, Vec::new()));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn closing_from_the_server_side_ends_the_connection() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let outbound = opened(harness.next());

    outbound.close();

    assert_eq!(
        goodbye(&mut client).await,
        (vec![], Some(CloseCode::Normal)),
        "a normal end, after which the client stays away"
    );
    assert_eq!(closed(harness.next()), CloseReason::Requested);
}

/// Telling a client why and closing is one thing to a consumer, and the why has to arrive.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn what_was_queued_before_closing_still_goes_out() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let outbound = opened(harness.next());

    for number in 0..100 {
        outbound
            .send(&sealed(number, b"last words"))
            .expect("queued");
    }
    outbound.close();
    drop(outbound);

    let (last_words, code) = goodbye(&mut client).await;
    let expected: Vec<_> = (0..100).map(|n| framed(n, b"last words")).collect();
    assert_eq!(last_words, expected);
    assert_eq!(code, Some(CloseCode::Normal));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connection_that_is_closing_takes_nothing_more() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let outbound = opened(harness.next());

    outbound.close();
    goodbye(&mut client).await;

    assert_eq!(outbound.send(&sealed(1, b"")), Err(SendError::Closed));
    assert!(outbound.is_closed());
}

/// More than any socket buffers, sent to a client that never reads.
async fn swamp(outbound: &octane_net::Outbound) -> Result<(), SendError> {
    let packet = sealed(1, &vec![0; 400_000]);
    for _ in 0..64 {
        outbound.send(&packet)?;
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_stops_reading_is_given_up_on() {
    let limits = ServerConfig {
        write_queue: usize::MAX,
        patience: Duration::from_millis(200),
        ..config()
    };
    let harness = Harness::start(limits).await;
    let _client = harness.connect().await;
    let outbound = opened(harness.next());

    // On a slow machine it may be given up on before all is sent.
    let sent = swamp(&outbound).await;
    assert!(matches!(sent, Ok(()) | Err(SendError::Closed)), "{sent:?}");

    assert_eq!(closed(harness.next()), CloseReason::Backlogged);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_too_far_behind_is_given_up_on() {
    let limits = ServerConfig {
        write_queue: 1_000_000,
        patience: Duration::from_millis(200),
        ..config()
    };
    let harness = Harness::start(limits).await;
    let _client = harness.connect().await;
    let outbound = opened(harness.next());

    assert_eq!(swamp(&outbound).await, Err(SendError::Backlogged));
    assert_eq!(closed(harness.next()), CloseReason::Backlogged);
}

/// A socket that says nothing at all does not hold its place.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_never_shakes_hands_is_let_go_and_not_reported() {
    use tokio::io::AsyncReadExt;

    let limits = ServerConfig {
        patience: Duration::from_millis(100),
        ..config()
    };
    let harness = Harness::start(limits).await;
    let mut silent = TcpStream::connect(harness.addr).await.expect("connected");

    let read = tokio::time::timeout(Duration::from_secs(5), silent.read(&mut [0; 1])).await;

    assert_eq!(read.expect("closed in time").expect("closed"), 0);
    assert!(harness.events.try_recv().is_err(), "there was no client");
}

/// Whoever is in no longer counts, and neither does whoever has gone.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_address_has_only_so_many_connections_that_are_not_the_games() {
    use tokio::io::AsyncReadExt;

    // This machine is trusted when it goes by 127.0.0.1, so it has to go by the address it has for others. Nothing is
    // sent to find that out.
    let own = std::net::UdpSocket::bind("0.0.0.0:0").expect("a free port");
    if own.connect("192.0.2.1:9").is_err() {
        return;
    }
    let own = own.local_addr().expect("an address").ip();

    let limits = ServerConfig {
        web_per_address: 1,
        ..config()
    };
    let harness = Harness::start_at((own, 0).into(), limits).await;
    let _one = harness.connect().await;
    let _two = harness.connect().await;
    harness.next();
    harness.next();

    let silent = TcpStream::connect(harness.addr).await.expect("connected");
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut third = TcpStream::connect(harness.addr).await.expect("connected");
    let read = tokio::time::timeout(Duration::from_secs(5), third.read(&mut [0; 1])).await;
    assert!(!matches!(read.expect("closed at once"), Ok(1..)));

    drop(silent);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let _fourth = harness.connect().await;
    harness.next();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_hotels_own_pages_may_connect() {
    let limits = ServerConfig {
        origins: Origins::parse("hotel.com"),
        ..ServerConfig::default()
    };
    let harness = Harness::start(limits).await;

    for refused in [
        harness.try_connect(&[("Origin", "https://evil.com")]).await,
        harness.try_connect(&[]).await,
    ] {
        assert_eq!(refused.err(), Some(403));
    }
    let page = [("Origin", "https://www.hotel.com")];
    assert!(harness.try_connect(&page).await.is_ok());
    opened(harness.next());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn whom_a_proxy_passes_on_is_told() {
    let limits = ServerConfig {
        proxies: Proxies::parse("X-Forwarded-For", "10.0.0.0/8").0,
        ..config()
    };
    let harness = Harness::start(limits).await;

    // The client's own header, and then the one the proxy added.
    let headers = [
        ("X-Forwarded-For", "1.1.1.1"),
        ("X-Forwarded-For", "203.0.113.9, 10.0.0.1"),
    ];
    let _client = harness.try_connect(&headers).await.expect("let in");

    let source = source(harness.next());
    assert!(source.is_proxy, "the test connects from this machine");
    assert_eq!(
        source.passed_on,
        Some("203.0.113.9".parse().expect("valid"))
    );
    assert!(source.peer.ip().is_loopback());
}

/// Shutting down lets nobody new in, and waits until those who are there have been seen off.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn shutting_down_waits_for_the_last_words() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let outbound = opened(harness.next());

    harness.shutdown.send(()).expect("still running");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!harness.server.is_finished(), "somebody is still connected");
    assert!(TcpStream::connect(harness.addr).await.is_err());

    outbound.send(&sealed(1, b"goodbye")).expect("queued");
    drop(outbound);
    assert_eq!(
        goodbye(&mut client).await,
        (vec![framed(1, b"goodbye")], Some(CloseCode::Away))
    );
    drop(client);
    harness.server.await.expect("it ends");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_disconnects_is_reported() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    client.close(None).await.expect("closed");

    assert_eq!(closed(harness.next()), CloseReason::PeerClosed);
    assert!(
        matches!(client.next().await, Some(Ok(Message::Close(_)))),
        "the goodbye was answered"
    );
}

/// Every connection gets its own identifier, so events about one cannot be taken for another's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connections_are_identified_apart() {
    let harness = Harness::start(config()).await;
    let _first = harness.connect().await;
    let one = opened(harness.next());
    let _second = harness.connect().await;
    let two = opened(harness.next());

    assert_ne!(one.id(), two.id());
}

/// Dropping every handle to a connection closes it: a consumer that turns a session away, or whose
/// session is torn down, does not have to remember to close the socket as well.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn dropping_the_last_handle_closes_the_connection() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;

    drop(opened(harness.next()));

    assert_eq!(closed(harness.next()), CloseReason::Abandoned);
    assert_eq!(goodbye(&mut client).await, (vec![], Some(CloseCode::Away)));
}

/// Says to a web page what it asked.
#[derive(Debug)]
struct Echo;

impl Answers for Echo {
    fn answer(&self, request: &WebRequest) -> WebReply {
        let body = String::from_utf8_lossy(&request.body);
        let WebRequest {
            method,
            path,
            address,
            ..
        } = request;
        WebReply {
            status: 200,
            headers: vec![("X-Two-Lines", "one\r\ntwo".to_owned())],
            body: format!("{method} {path} {address} {body}").into_bytes(),
        }
    }

    fn busy(&self) -> WebReply {
        WebReply {
            status: 503,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }
}

/// A server that has web pages answered.
async fn with_web() -> Harness {
    Harness::start(ServerConfig {
        origins: Origins::parse("hotel.com"),
        proxies: Proxies::parse("X-Real-IP", "").0,
        web: Some(Web::new(Arc::new(Echo), 2)),
        patience: Duration::from_millis(300),
        ..ServerConfig::default()
    })
    .await
}

/// Sends this, and gives back everything that is said to it until the server hangs up.
async fn ask(harness: &Harness, what: &str) -> String {
    let mut stream = TcpStream::connect(harness.addr).await.unwrap();
    stream.write_all(what.as_bytes()).await.unwrap();
    let mut told = String::new();
    let reading = stream.read_to_string(&mut told);
    let read = tokio::time::timeout(Duration::from_secs(5), reading).await;
    read.expect("the server hangs up").unwrap();
    told
}

#[tokio::test]
async fn a_web_page_asks_several_things_over_one_connection() {
    let harness = with_web().await;
    let told = ask(
        &harness,
        "POST /a?b=c HTTP/1.1\r\nX-Real-IP: 9.9.9.9\r\nContent-Length: 5\r\n\r\nhello\
         GET /d HTTP/1.1\r\nConnection: close\r\n\r\n",
    )
    .await;
    assert!(
        told.contains("\r\n\r\nPOST /a 9.9.9.9 helloHTTP/1.1 200 OK\r\n"),
        "{told}"
    );
    assert!(told.ends_with("\r\n\r\nGET /d 127.0.0.1 "), "{told}");
    assert!(!told.contains("two"), "no header has two lines");
    assert!(harness.events.try_recv().is_err(), "nobody is in the hotel");
}

#[tokio::test]
async fn only_the_hotels_own_pages_may_read_an_answer() {
    let harness = with_web().await;
    let allowed = "Access-Control-Allow-Origin: https://hotel.com:81\r\n";
    for (page, may) in [("hotel.com:81", true), ("evil.com", false)] {
        let told = ask(
            &harness,
            &format!("GET / HTTP/1.1\r\nOrigin: https://{page}\r\nConnection: close\r\n\r\n"),
        )
        .await;
        assert_eq!(told.contains(allowed), may, "{told}");
        assert_eq!(told.contains("Allow-Credentials"), may, "{told}");
    }
}

#[tokio::test]
async fn a_browser_is_told_what_it_may_ask() {
    let harness = with_web().await;
    let told = ask(
        &harness,
        "OPTIONS / HTTP/1.1\r\nAccess-Control-Request-Headers: x-one\r\n\r\n",
    )
    .await;
    assert!(told.starts_with("HTTP/1.1 204 No Content\r\n"), "{told}");
    assert!(
        told.contains("Access-Control-Allow-Headers: x-one\r\n"),
        "{told}"
    );
    let told = ask(&harness, "HEAD / HTTP/1.1\r\nConnection: close\r\n\r\n").await;
    assert!(told.contains("Content-Length: 17\r\n"), "{told}");
    assert!(told.ends_with("\r\n\r\n"), "{told}");
}

#[tokio::test]
async fn a_request_that_is_too_much_or_makes_no_sense_is_the_last() {
    let harness = with_web().await;
    for (header, status) in [
        ("Content-Length: 500001", "413"),
        ("Content-Length: +5", "400"),
        ("Content-Length: 5\r\nContent-Length: 6", "400"),
        ("Transfer-Encoding: chunked", "411"),
    ] {
        let told = ask(&harness, &format!("POST / HTTP/1.1\r\n{header}\r\n\r\n")).await;
        assert!(told.starts_with(&format!("HTTP/1.1 {status} ")), "{told}");
    }
    assert_eq!(ask(&harness, "nonsense\r\n\r\n").await, "");
    let endless = format!("GET / HTTP/1.1\r\nX: {}", "x".repeat(17_000));
    assert_eq!(ask(&harness, &endless).await, "");
}

#[tokio::test]
async fn a_page_that_keeps_its_connection_does_not_keep_the_server_open() {
    let harness = with_web().await;
    let mut stream = TcpStream::connect(harness.addr).await.unwrap();
    stream.write_all(b"GET / HTTP/1.1\r\n\r\n").await.unwrap();
    assert!(stream.read(&mut [0; 4096]).await.unwrap() > 0);
    harness.shutdown.send(()).unwrap();
    let closed = tokio::time::timeout(Duration::from_secs(5), harness.server).await;
    closed.expect("it does not wait").unwrap();
}

/// A client that has agreed on a key for each way.
struct Agreed {
    client: Client,
    cipher: ClientSide,
}

/// What a client seals with and opens with, one key for each way, and how much went over each.
struct ClientSide {
    keys: [LessSafeKey; 2],
    counts: [u64; 2],
}

#[expect(
    clippy::indexing_slicing,
    reason = "a test that ends there has found something"
)]
impl ClientSide {
    fn mark(&mut self, way: usize) -> [u8; 12] {
        let mut mark = [0; 12];
        mark[..4].copy_from_slice(&[[0, 0, 0, 1], [0, 0, 0, 2]][way]);
        mark[4..].copy_from_slice(&self.counts[way].to_be_bytes());
        self.counts[way] += 1;
        mark
    }

    fn seal(&mut self, plain: &[u8]) -> Vec<u8> {
        let mark = self.mark(0);
        let mut sealed = plain.to_vec();
        self.keys[0]
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(mark),
                Aad::empty(),
                &mut sealed,
            )
            .unwrap();
        [&mark[..], &sealed].concat()
    }

    fn open(&mut self, sealed: &[u8]) -> Vec<u8> {
        let mark = self.mark(1);
        assert_eq!(sealed[..12], mark);
        let mut plain = sealed[12..].to_vec();
        let nonce = Nonce::assume_unique_for_key(mark);
        let opened = self.keys[1].open_in_place(nonce, Aad::empty(), &mut plain);
        opened.unwrap().to_vec()
    }
}

/// Agrees on a key for each way with the server, whose public key to sign with this is.
#[expect(
    clippy::indexing_slicing,
    reason = "a test that ends there has found something"
)]
async fn agree(harness: &Harness, signs_with: &[u8]) -> Agreed {
    let asked = [("sec-websocket-protocol", "something, octane-ws-v2")];
    let mut client = harness.try_connect(&asked).await.expect("it is let in");
    let hello = next_binary(&mut client).await;
    assert_eq!(hello[..7], [0xC0, 0xDE, 0xC0, 0xDE, 1, 0, 91]);
    let (half, signature) = (&hello[7..98], &hello[100..]);
    assert_eq!(hello[98..100], [0, 64]);
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &signs_with[26..])
        .verify(half, signature)
        .expect("it is signed by the hotel");

    let secret = EphemeralPrivateKey::generate(&ECDH_P256, &SystemRandom::new()).unwrap();
    let ours = [&half[..26], secret.compute_public_key().unwrap().as_ref()].concat();
    let theirs = agreement::UnparsedPublicKey::new(&ECDH_P256, &half[26..]);
    let keys = agree_ephemeral(secret, &theirs, |secret| {
        let halves = digest(&SHA256, &[half, &ours].concat());
        ["octane-ws-v2 c2s", "octane-ws-v2 s2c"].map(|way| {
            let secret = Salt::new(HKDF_SHA256, &[]).extract(secret);
            let parts = [way.as_bytes(), halves.as_ref()];
            let key = secret.expand(&parts, &AES_256_GCM).unwrap();
            LessSafeKey::new(UnboundKey::from(key))
        })
    });
    let answer = [&[0xC0, 0xDE, 0xC0, 0xDE, 2, 0, 91], &ours[..]].concat();
    client.send(Message::binary(answer)).await.unwrap();
    let cipher = ClientSide {
        keys: keys.unwrap(),
        counts: [0; 2],
    };
    Agreed { client, cipher }
}

fn sealing() -> (ServerConfig, Vec<u8>) {
    let (key, _) = SigningKey::make().unwrap();
    let public = key.public();
    let config = ServerConfig {
        sealing: Some(Sealing {
            signs_with: Some(Arc::new(key)),
        }),
        ..config()
    };
    (config, public)
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_said_is_sealed_both_ways_once_there_is_a_key() {
    let (config, public) = sealing();
    let harness = Harness::start(config).await;
    let Agreed {
        mut client,
        mut cipher,
    } = agree(&harness, &public).await;
    // Whatever it says right after its half is heard, in several messages or in one.
    for said in [b"a", b"b"] {
        let message = cipher.seal(&framed(4000, said));
        client.send(Message::binary(message)).await.unwrap();
    }
    let ConnectionEvent::Opened { outbound, .. } = harness.next() else {
        panic!("it opens first");
    };
    for said in [b"a", b"b"] {
        let heard = harness.next();
        assert!(matches!(heard, ConnectionEvent::Packet { body, .. } if body == said));
    }
    for said in [b"one", b"two"] {
        outbound.send(&sealed(10, said)).unwrap();
        let sent = next_binary(&mut client).await;
        assert_eq!(cipher.open(&sent), framed(10, said));
    }

    // The same thing is not heard twice.
    let message = cipher.seal(&framed(4000, b"c"));
    for _ in 0..2 {
        client.send(Message::binary(message.clone())).await.unwrap();
    }
    assert!(matches!(harness.next(), ConnectionEvent::Packet { .. }));
    let end = harness.next();
    assert!(
        matches!(end, ConnectionEvent::Closed { reason, .. } if reason == CloseReason::BadSeal),
        "{end:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_answers_with_no_key_is_let_go_and_nobody_hears_of_it() {
    let (config, _) = sealing();
    let harness = Harness::start(config).await;
    let mut client = harness.connect().await;
    next_binary(&mut client).await;
    client
        .send(Message::binary(framed(4000, b"a packet as it is")))
        .await
        .unwrap();
    let end = client.next().await;
    assert!(!matches!(end, Some(Ok(Message::Binary(_)))), "{end:?}");
    assert!(
        harness
            .events
            .recv_timeout(Duration::from_millis(100))
            .is_err()
    );
}

/// A full room has thousands of small things to say at once.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_is_sent_thousands_of_packets_at_once_gets_them_all_in_order() {
    let harness = Harness::start(config()).await;
    let mut client = harness.connect().await;
    let outbound = opened(harness.next());

    for number in 0..20_000_i32 {
        let packet = sealed(1, &number.to_be_bytes());
        assert_eq!(outbound.send(&packet), Ok(()), "{number}");
    }

    for number in 0..20_000_i32 {
        let expected = framed(1, &number.to_be_bytes());
        assert_eq!(next_binary(&mut client).await, expected);
    }
    assert!(harness.events.try_recv().is_err(), "it is still there");
}
