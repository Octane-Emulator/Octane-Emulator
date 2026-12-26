//! Building packets, against hand-written bytes.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use polaris_protocol::{Header, PacketReader, PacketWriter, WriteError, frame};

/// The whole frame, spelled out: length, header, then the fields in order.
#[test]
fn writes_a_hand_written_packet() {
    let mut packet = PacketWriter::new(Header::new(3005));
    packet.write_i32(42);
    packet.write_string("hello").unwrap();

    assert_eq!(
        packet.finish().unwrap(),
        [
            0x00, 0x00, 0x00, 0x0D, // length: header (2) + i32 (4) + string (2 + 5) = 13
            0x0B, 0xBD, // header 3005
            0x00, 0x00, 0x00, 0x2A, // 42
            0x00, 0x05, b'h', b'e', b'l', b'l', b'o',
        ]
    );
}

/// The length field counts the header and the body, never itself.
#[test]
fn an_empty_packet_announces_two_bytes() {
    let packet = PacketWriter::new(Header::new(9999));

    assert_eq!(
        packet.finish().unwrap(),
        [0x00, 0x00, 0x00, 0x02, 0x27, 0x0F]
    );
}

#[test]
fn writes_each_field_type() {
    let mut packet = PacketWriter::new(Header::new(1));
    packet.write_u8(0xAB);
    packet.write_i16(-2);
    packet.write_u16(65_535);
    packet.write_i32(-1);
    packet.write_bool(true);
    packet.write_bool(false);
    packet.write_bool_as_i32(true);
    packet.write_f64(1.0);
    packet.write_raw(&[0xDE, 0xAD]);

    assert_eq!(
        &packet.finish().unwrap()[6..],
        [
            0xAB, // u8
            0xFF, 0xFE, // i16 -2
            0xFF, 0xFF, // u16 65535
            0xFF, 0xFF, 0xFF, 0xFF, // i32 -1
            0x01, 0x00, // bool true, false
            0x00, 0x00, 0x00, 0x01, // bool as i32
            0x3F, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // f64 1.0
            0xDE, 0xAD, // raw
        ]
    );
}

#[test]
fn a_string_length_counts_utf8_bytes() {
    let mut packet = PacketWriter::new(Header::new(1));
    packet.write_string("è").unwrap();

    assert_eq!(&packet.finish().unwrap()[6..], [0x00, 0x02, 0xC3, 0xA8]);
}

#[test]
fn tracks_the_body_length() {
    let mut packet = PacketWriter::new(Header::new(1));
    assert_eq!(packet.body_len(), 0);

    packet.write_i32(0);
    assert_eq!(packet.body_len(), 4);

    packet.write_string("abc").unwrap();
    assert_eq!(packet.body_len(), 9);
    assert_eq!(packet.header(), Header::new(1));
}

/// The reference implementation writes the low 16 bits of an over-long string's length, which puts
/// a frame on the wire that cannot be parsed. This refuses instead.
#[test]
fn refuses_a_string_too_long_for_its_length_field() {
    let long = "a".repeat(usize::from(u16::MAX) + 1);
    let mut packet = PacketWriter::new(Header::new(1));

    assert_eq!(
        packet.write_string(&long),
        Err(WriteError::StringTooLong {
            bytes: usize::from(u16::MAX) + 1
        })
    );
}

/// A string of exactly the largest describable length is fine.
#[test]
fn accepts_a_string_of_the_largest_describable_length() {
    let long = "a".repeat(usize::from(u16::MAX));
    let mut packet = PacketWriter::new(Header::new(1));

    packet.write_string(&long).unwrap();
    assert_eq!(packet.body_len(), usize::from(u16::MAX) + 2);
}

#[test]
fn refuses_a_packet_larger_than_the_protocol_allows() {
    let mut packet = PacketWriter::new(Header::new(1));
    packet.write_raw(&vec![0u8; frame::MAX_BODY_LENGTH + 1]);

    assert_eq!(
        packet.finish(),
        Err(WriteError::FrameTooLong {
            bytes: frame::MAX_FRAME_LENGTH + 1
        })
    );
}

#[test]
fn accepts_a_packet_of_exactly_the_maximum() {
    let mut packet = PacketWriter::new(Header::new(1));
    packet.write_raw(&vec![0u8; frame::MAX_BODY_LENGTH]);

    assert_eq!(packet.finish().unwrap().len(), frame::MAX_FRAME_LENGTH);
}

/// What the writer builds, the decoder and reader take apart again.
#[test]
fn round_trips_through_the_frame_codec() {
    let mut packet = PacketWriter::new(Header::new(1234));
    packet.write_string("pippo").unwrap();
    packet.write_i32(-77);
    packet.write_bool(true);
    let bytes = packet.finish().unwrap();

    let (decoded, consumed) = frame::decode(&bytes).unwrap().expect("a whole frame");
    assert_eq!(consumed, bytes.len());
    assert_eq!(decoded.header, Header::new(1234));

    let mut reader = PacketReader::new(decoded.body);
    assert_eq!(reader.read_string().unwrap(), "pippo");
    assert_eq!(reader.read_i32().unwrap(), -77);
    assert!(reader.read_bool().unwrap());
    assert!(reader.is_empty());
}
