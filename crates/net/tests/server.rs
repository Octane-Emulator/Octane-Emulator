//! The connection layer over a real socket: a real WebSocket client against a real listener.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use polaris_net::{
    CROSS_DOMAIN_POLICY, CloseReason, ConnectionEvent, KeepaliveConfig, Ping, RateLimitConfig,
    ServerConfig, serve,
};
use polaris_protocol::{Header, frame};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async};

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// Encodes a packet as a client would send it.
fn framed(header: u16, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    frame::encode_into(&mut out, Header::new(header), body).expect("the body fits");
    out
}

/// A running server on a port the operating system chose.
struct Harness {
    addr: SocketAddr,
    events: Receiver<ConnectionEvent>,
}

impl Harness {
    async fn start(config: ServerConfig) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let addr = listener.local_addr().expect("a local address");
        let (sender, events) = channel();

        tokio::spawn(async move {
            drop(serve(listener, config, sender).await);
        });

        Self { addr, events }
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

    /// The next event that is not a latency report.
    fn next_ignoring_latency(&self) -> ConnectionEvent {
        loop {
            let event = self.next();
            if !matches!(event, ConnectionEvent::Latency { .. }) {
                return event;
            }
        }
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

fn opened(event: ConnectionEvent) -> polaris_net::Outbound {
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
    let harness = Harness::start(ServerConfig::default()).await;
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
    let harness = Harness::start(ServerConfig::default()).await;
    let mut client = harness.connect().await;
    let outbound = opened(harness.next());

    outbound
        .send(Header::new(2), b"to the client")
        .expect("queued");

    assert_eq!(next_binary(&mut client).await, framed(2, b"to the client"));
}

/// A packet split across WebSocket messages must still arrive whole — the case a reader that
/// assumes one message is one packet gets wrong.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_packet_split_across_messages_arrives_whole() {
    let harness = Harness::start(ServerConfig::default()).await;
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
    let harness = Harness::start(ServerConfig::default()).await;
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
    let harness = Harness::start(ServerConfig::default()).await;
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
    let harness = Harness::start(ServerConfig::default()).await;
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
    let config = ServerConfig {
        rate_limit: RateLimitConfig {
            per_kind: 2,
            global: u32::MAX,
            window_seconds: 10,
            disconnect_after: 1,
        },
        ..ServerConfig::default()
    };
    let harness = Harness::start(config).await;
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
    let config = ServerConfig {
        rate_limit: RateLimitConfig {
            per_kind: u32::MAX,
            global: 3,
            window_seconds: 10,
            disconnect_after: 0,
        },
        exempt_from_global: Arc::new(HashSet::from([exempt])),
        ..ServerConfig::default()
    };
    let harness = Harness::start(config).await;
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
    let config = ServerConfig {
        ping: Some(Ping {
            frame: Arc::new(framed(3928, b"")),
            pong,
            config: KeepaliveConfig {
                ping_every: Duration::from_millis(100),
                pong_timeout: Duration::from_millis(260),
            },
        }),
        ..ServerConfig::default()
    };
    let harness = Harness::start(config).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    assert_eq!(next_binary(&mut client).await, framed(3928, b""));
    assert_eq!(closed(harness.next()), CloseReason::PongTimeout);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn answering_a_ping_reports_the_latency_and_keeps_the_connection() {
    let pong = Header::new(2999);
    let config = ServerConfig {
        ping: Some(Ping {
            frame: Arc::new(framed(3928, b"")),
            pong,
            config: KeepaliveConfig {
                ping_every: Duration::from_millis(100),
                pong_timeout: Duration::from_millis(5_000),
            },
        }),
        ..ServerConfig::default()
    };
    let harness = Harness::start(config).await;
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
    let harness = Harness::start(ServerConfig::default()).await;
    let _client = harness.connect().await;
    let outbound = opened(harness.next());

    outbound.close();

    assert_eq!(
        closed(harness.next_ignoring_latency()),
        CloseReason::Requested
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_client_that_disconnects_is_reported() {
    let harness = Harness::start(ServerConfig::default()).await;
    let mut client = harness.connect().await;
    let _outbound = opened(harness.next());

    client.close(None).await.expect("closed");

    assert_eq!(closed(harness.next()), CloseReason::PeerClosed);
}

/// Every connection gets its own identifier, so events about one cannot be taken for another's.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn connections_are_identified_apart() {
    let harness = Harness::start(ServerConfig::default()).await;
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
    let harness = Harness::start(ServerConfig::default()).await;
    let _client = harness.connect().await;

    drop(opened(harness.next()));

    assert_eq!(closed(harness.next()), CloseReason::Requested);
}
