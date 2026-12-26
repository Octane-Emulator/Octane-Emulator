//! What the client is told about a unit, held to the reference implementation.
//!
//! `tests/golden/unit-oracle.txt` comes from the emulator's own `RoomUnitStatus` and `Rotation`,
//! vendored unmodified, and from Java itself for how a height is written. Regenerate it with
//! `tools/java-oracle/regenerate.sh`.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_game::{Direction, Position, Status, height};

const GOLDEN: &str = include_str!("golden/unit-oracle.txt");

/// The lines of one kind, without the word that says so, each with as many fields as are asked for.
fn lines<const FIELDS: usize>(kind: &str) -> Vec<[&'static str; FIELDS]> {
    let lines: Vec<[&str; FIELDS]> = GOLDEN
        .lines()
        .filter_map(|line| line.strip_prefix(kind)?.strip_prefix('\t'))
        .map(|line| {
            let fields: Vec<&str> = line.split('\t').collect();
            fields.try_into().expect("the right number of fields")
        })
        .collect();
    assert!(!lines.is_empty(), "the golden file has no {kind} lines");
    lines
}

#[test]
fn the_statuses_are_the_emulators_and_end_when_its_do() {
    let theirs: Vec<(&str, bool)> = lines("status")
        .into_iter()
        .map(|[key, ends]| (key, ends.parse().expect("a flag")))
        .collect();
    let ours: Vec<(&str, bool)> = Status::ALL
        .iter()
        .map(|status| (status.key(), status.ends_on_step()))
        .collect();

    assert_eq!(ours, theirs);
}

#[test]
fn a_unit_turns_the_way_the_emulators_does() {
    for [dx, dy, expected] in lines("turn") {
        let offset = |by: &str| u16::try_from(10 + by.parse::<i32>().unwrap()).unwrap();
        let towards =
            Direction::towards(Position::new(10, 10), Position::new(offset(dx), offset(dy)));

        if (dx, dy) == ("0", "0") {
            // The emulator calls this north. Here it is no direction, and nothing turns.
            assert_eq!(towards, None);
        } else {
            let rotation = towards.map(Direction::rotation).map(|r| r.to_string());
            assert_eq!(
                rotation.as_deref(),
                Some(expected),
                "{dx}, {dy}: {rotation:?}"
            );
        }
    }
}

#[test]
fn a_height_is_written_as_java_writes_it() {
    for [bits, expected] in lines("decimal") {
        let bits = u64::from_str_radix(bits, 16).expect("raw bits");
        assert_eq!(height::text(f64::from_bits(bits)), expected);
    }
}
