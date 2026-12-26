//! Byte-for-byte fidelity against the reference implementation.
//!
//! `tests/golden/java-oracle.txt` is produced by `tools/java-oracle/Oracle.java`, which builds the
//! same packets with Java's `DataOutput` — the interface Netty's `ByteBufOutputStream` implements,
//! and whose contract fixes the layout of every primitive the emulator writes. Each case below is
//! rebuilt with [`PacketWriter`] and must come out identical.
//!
//! Regenerate the golden file with:
//!
//! ```sh
//! java tools/java-oracle/Oracle.java > crates/protocol/tests/golden/java-oracle.txt
//! ```

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use polaris_protocol::{Header, PacketReader, PacketWriter, frame};

const GOLDEN: &str = include_str!("golden/java-oracle.txt");

/// Rebuilds a case from the golden file, or `None` when this test does not know it.
fn build(name: &str) -> Option<Vec<u8>> {
    let packet = match name {
        "empty" => PacketWriter::new(Header::new(9999)),
        "int_and_string" => {
            let mut packet = PacketWriter::new(Header::new(3005));
            packet.write_i32(42);
            packet.write_string("hello").unwrap();
            packet
        }
        "empty_string" => {
            let mut packet = PacketWriter::new(Header::new(1));
            packet.write_string("").unwrap();
            packet
        }
        "utf8_string" => {
            let mut packet = PacketWriter::new(Header::new(1));
            packet.write_string("è").unwrap();
            packet
        }
        "utf8_mixed" => {
            let mut packet = PacketWriter::new(Header::new(1));
            packet.write_string("Città 東京 🏨").unwrap();
            packet
        }
        "every_field" => {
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
            packet
        }
        "numeric_edges" => {
            let mut packet = PacketWriter::new(Header::new(42));
            packet.write_i32(i32::MIN);
            packet.write_i32(i32::MAX);
            packet.write_i32(0);
            packet.write_i16(i16::MIN);
            packet.write_i16(i16::MAX);
            packet
        }
        "doubles" => {
            let mut packet = PacketWriter::new(Header::new(7));
            packet.write_f64(0.0);
            packet.write_f64(-0.0);
            packet.write_f64(0.1);
            packet.write_f64(-1.5);
            // Java's Double.MIN_VALUE is the smallest *subnormal*, not Rust's MIN_POSITIVE.
            packet.write_f64(f64::from_bits(1));
            packet.write_f64(f64::MAX);
            packet.write_f64(f64::INFINITY);
            packet.write_f64(f64::NEG_INFINITY);
            packet
        }
        "header_low" => PacketWriter::new(Header::new(11)),
        "header_high" => PacketWriter::new(Header::new(10_322)),
        _ => return None,
    };
    Some(packet.finish().unwrap())
}

/// The golden file's cases, as (name, bytes).
fn golden_cases() -> Vec<(&'static str, Vec<u8>)> {
    GOLDEN
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .map(|line| {
            let (name, hex) = line
                .split_once('\t')
                .unwrap_or_else(|| panic!("malformed golden line: {line:?}"));
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).expect("hex"))
                .collect();
            (name, bytes)
        })
        .collect()
}

#[test]
fn the_golden_file_has_cases() {
    assert!(
        golden_cases().len() >= 10,
        "the golden file looks empty or truncated"
    );
}

/// Every case the oracle produced must be rebuilt here; a case this test does not know would
/// otherwise pass by being skipped.
#[test]
fn every_golden_case_is_covered() {
    let unknown: Vec<_> = golden_cases()
        .into_iter()
        .filter(|(name, _)| build(name).is_none())
        .map(|(name, _)| name)
        .collect();

    assert!(
        unknown.is_empty(),
        "golden cases with no Rust counterpart: {unknown:?}"
    );
}

#[test]
fn the_writer_matches_the_reference_implementation() {
    for (name, expected) in golden_cases() {
        let Some(actual) = build(name) else { continue };
        assert_eq!(
            hex(&actual),
            hex(&expected),
            "case {name}: the writer and the reference implementation disagree"
        );
    }
}

/// What the reference implementation wrote, this crate reads back as the same packet.
#[test]
fn the_codec_round_trips_the_reference_implementation_bytes() {
    for (name, bytes) in golden_cases() {
        let (decoded, consumed) = frame::decode(&bytes)
            .unwrap_or_else(|error| panic!("case {name}: {error}"))
            .unwrap_or_else(|| panic!("case {name}: not a whole frame"));

        assert_eq!(consumed, bytes.len(), "case {name}");

        // The body is exactly what follows the length prefix and the header.
        assert_eq!(decoded.body, &bytes[6..], "case {name}");
    }
}

#[test]
fn reads_back_the_reference_implementation_string_packet() {
    let cases = golden_cases();
    let (_, bytes) = cases
        .iter()
        .find(|(name, _)| *name == "int_and_string")
        .expect("case present");

    let (decoded, _) = frame::decode(bytes).unwrap().expect("a whole frame");
    assert_eq!(decoded.header, Header::new(3005));

    let mut reader = PacketReader::new(decoded.body);
    assert_eq!(reader.read_i32().unwrap(), 42);
    assert_eq!(reader.read_string().unwrap(), "hello");
    assert!(reader.is_empty());
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
            let _ = write!(out, "{byte:02x}");
            out
        })
}
