//! Reassembly of packets from WebSocket payloads.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_net::stream::{Packets, Received};
use polaris_protocol::{Header, frame};

/// Encodes one packet the way a client would send it.
fn framed(header: u16, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    frame::encode_into(&mut out, Header::new(header), body).expect("the body fits in a frame");
    out
}

#[test]
fn an_empty_stream_yields_nothing() {
    let mut packets = Packets::new();

    assert_eq!(packets.pop(), Ok(None));
    assert_eq!(packets.buffered(), 0);
    assert_eq!(packets.first(), None);
}

#[test]
fn one_payload_holding_one_packet() {
    let mut packets = Packets::new();
    packets.push(&framed(4000, b"hello"));

    assert_eq!(
        packets.pop(),
        Ok(Some(Received {
            header: Header::new(4000),
            body: b"hello".to_vec(),
        }))
    );
    assert_eq!(packets.pop(), Ok(None));
    assert_eq!(packets.buffered(), 0, "the packet was consumed");
}

/// A client may batch: one payload, several packets, all of which must come out in order.
#[test]
fn one_payload_holding_several_packets() {
    let mut packets = Packets::new();
    let mut payload = framed(1, b"a");
    payload.extend_from_slice(&framed(2, b"bb"));
    payload.extend_from_slice(&framed(3, b""));
    packets.push(&payload);

    let drained: Vec<_> = std::iter::from_fn(|| packets.pop().expect("valid frames")).collect();

    assert_eq!(
        drained,
        [
            Received {
                header: Header::new(1),
                body: b"a".to_vec()
            },
            Received {
                header: Header::new(2),
                body: b"bb".to_vec()
            },
            Received {
                header: Header::new(3),
                body: Vec::new()
            },
        ]
    );
}

/// The case that breaks a one-payload-is-one-packet reader: a packet arriving a byte at a time.
#[test]
fn a_packet_split_across_payloads_is_reassembled() {
    let whole = framed(4000, b"split across payloads");
    let mut packets = Packets::new();

    let (last, head) = whole.split_last().expect("the frame is not empty");
    for byte in head {
        packets.push(std::slice::from_ref(byte));
        assert_eq!(packets.pop(), Ok(None), "incomplete until the last byte");
    }
    packets.push(std::slice::from_ref(last));

    assert_eq!(
        packets.pop(),
        Ok(Some(Received {
            header: Header::new(4000),
            body: b"split across payloads".to_vec(),
        }))
    );
}

/// A payload that ends mid-packet leaves the remainder buffered for the next one.
#[test]
fn a_trailing_part_packet_waits_for_the_rest() {
    let first = framed(1, b"done");
    let second = framed(2, b"later");
    let partial = second
        .get(..3)
        .expect("the frame is longer than three bytes");
    let remainder = second
        .get(3..)
        .expect("the frame is longer than three bytes");
    let mut stream = first.clone();
    stream.extend_from_slice(partial);

    let mut packets = Packets::new();
    packets.push(&stream);

    assert_eq!(
        packets.pop().expect("valid").map(|p| p.header),
        Some(Header::new(1))
    );
    assert_eq!(packets.pop(), Ok(None));
    assert_eq!(packets.buffered(), 3, "the part packet is kept");

    packets.push(remainder);
    assert_eq!(
        packets.pop().expect("valid").map(|p| p.header),
        Some(Header::new(2))
    );
}

/// A frame announcing more than the ceiling is refused on its length prefix alone, so a client
/// cannot make the server buffer an arbitrary amount by promising a huge frame.
#[test]
fn an_over_long_frame_is_refused_before_its_body() {
    let mut packets = Packets::new();
    let announced = u32::try_from(frame::MAX_FRAME_LENGTH).expect("fits") + 1;
    packets.push(&announced.to_be_bytes());

    assert!(packets.pop().is_err(), "refused on the prefix alone");
    assert_eq!(packets.buffered(), 4, "and no body was waited for");
}

#[test]
fn the_first_byte_is_readable_for_the_policy_probe() {
    let mut packets = Packets::new();
    packets.push(b"<policy-file-request/>");

    assert_eq!(packets.first(), Some(b'<'));
    assert_eq!(
        packets.buffered(),
        22,
        "probing does not consume: a game connection still needs these bytes"
    );
}
