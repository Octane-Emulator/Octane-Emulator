//! Reading packet bodies, against hand-written bytes.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use polaris_protocol::{PacketReader, ReadError};

#[test]
fn integers_are_big_endian() {
    let mut reader = PacketReader::new(&[0x01, 0x02, 0x03, 0x04]);
    assert_eq!(reader.read_i32().unwrap(), 0x0102_0304);

    let mut reader = PacketReader::new(&[0x7F, 0xFF]);
    assert_eq!(reader.read_i16().unwrap(), 32_767);

    let mut reader = PacketReader::new(&[0xFF, 0xFF]);
    assert_eq!(reader.read_i16().unwrap(), -1);
    let mut reader = PacketReader::new(&[0xFF, 0xFF]);
    assert_eq!(reader.read_u16().unwrap(), 65_535);
}

#[test]
fn reads_a_negative_integer() {
    let mut reader = PacketReader::new(&[0xFF, 0xFF, 0xFF, 0xFF]);
    assert_eq!(reader.read_i32().unwrap(), -1);
}

/// IEEE 754, big-endian: 1.0 is 0x3FF0000000000000.
#[test]
fn doubles_are_ieee754_big_endian() {
    let mut reader = PacketReader::new(&[0x3F, 0xF0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    assert!((reader.read_f64().unwrap() - 1.0).abs() < f64::EPSILON);
}

/// Only `1` is true. The reference implementation compares the byte to 1 rather than to zero, so
/// `2` is false, and that has to stay true here.
#[test]
fn only_one_is_true() {
    assert!(!PacketReader::new(&[0x00]).read_bool().unwrap());
    assert!(PacketReader::new(&[0x01]).read_bool().unwrap());
    assert!(!PacketReader::new(&[0x02]).read_bool().unwrap());
    assert!(!PacketReader::new(&[0xFF]).read_bool().unwrap());
}

#[test]
fn reads_a_string_as_a_u16_length_then_utf8() {
    let mut reader = PacketReader::new(&[0x00, 0x05, b'h', b'e', b'l', b'l', b'o']);
    assert_eq!(reader.read_string().unwrap(), "hello");
    assert!(reader.is_empty());
}

#[test]
fn reads_an_empty_string() {
    let mut reader = PacketReader::new(&[0x00, 0x00]);
    assert_eq!(reader.read_string().unwrap(), "");
}

/// The length counts bytes, not characters: "è" is two bytes of UTF-8.
#[test]
fn a_string_length_counts_bytes() {
    let mut reader = PacketReader::new(&[0x00, 0x03, 0xC3, 0xA8, b'!']);
    assert_eq!(reader.read_string().unwrap(), "è!");
}

/// Java's `new String(bytes, UTF_8)` replaces malformed input instead of throwing, so a packet with
/// a broken string still reaches its handler.
#[test]
fn invalid_utf8_is_replaced_not_refused() {
    let mut reader = PacketReader::new(&[0x00, 0x03, b'a', 0xFF, b'b']);
    assert_eq!(reader.read_string().unwrap(), "a\u{FFFD}b");
}

#[test]
fn fields_are_read_in_order() {
    let body = [
        0x00, 0x00, 0x00, 0x07, // i32 7
        0x01, // bool true
        0x00, 0x02, b'o', b'k', // "ok"
    ];
    let mut reader = PacketReader::new(&body);

    assert_eq!(reader.read_i32().unwrap(), 7);
    assert!(reader.read_bool().unwrap());
    assert_eq!(reader.read_string().unwrap(), "ok");
    assert!(reader.is_empty());
    assert_eq!(reader.position(), body.len());
}

#[test]
fn reading_past_the_end_is_an_error() {
    let mut reader = PacketReader::new(&[0x00, 0x01]);

    assert_eq!(
        reader.read_i32(),
        Err(ReadError::Truncated {
            wanted: 4,
            remaining: 2
        })
    );
}

/// A failed read consumes nothing, so a caller can recover or report the position.
#[test]
fn a_failed_read_does_not_advance() {
    let mut reader = PacketReader::new(&[0x00, 0x01]);

    assert!(reader.read_i32().is_err());
    assert_eq!(reader.position(), 0);
    assert_eq!(reader.remaining(), 2);
    assert_eq!(reader.read_u16().unwrap(), 1);
}

/// The reference implementation's tolerance, reachable only by asking for it.
#[test]
fn the_tolerant_path_yields_defaults() {
    let mut reader = PacketReader::new(&[]);

    assert_eq!(reader.read_i32().unwrap_or_default(), 0);
    assert_eq!(reader.read_i16().unwrap_or_default(), 0);
    assert!(!reader.read_bool().unwrap_or_default());
}

/// A string whose announced length overruns the body yields the part that arrived, as the
/// reference implementation does by clamping the length to what is buffered.
#[test]
fn a_clamped_string_keeps_what_arrived() {
    let mut reader = PacketReader::new(&[0x00, 0x10, b'h', b'i']);

    assert_eq!(reader.read_string_clamped(), "hi");
    assert!(reader.is_empty());
}

#[test]
fn a_clamped_string_without_a_length_is_empty() {
    assert_eq!(PacketReader::new(&[]).read_string_clamped(), "");
    assert_eq!(PacketReader::new(&[0x00]).read_string_clamped(), "");
}

/// The strict reader refuses what the clamping one accepts; both are available on purpose.
#[test]
fn the_strict_reader_refuses_a_short_string() {
    let mut reader = PacketReader::new(&[0x00, 0x10, b'h', b'i']);

    assert_eq!(
        reader.read_string(),
        Err(ReadError::Truncated {
            wanted: 16,
            remaining: 2
        })
    );
}

#[test]
fn read_bytes_borrows_the_body() {
    let body = [0x01, 0x02, 0x03];
    let mut reader = PacketReader::new(&body);

    assert_eq!(reader.read_bytes(2).unwrap(), &[0x01, 0x02]);
    assert_eq!(reader.peek_rest(), &[0x03]);
    assert_eq!(reader.remaining(), 1);
}
