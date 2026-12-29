//! What somebody who buys something is told, held to the emulator's own packets.

use polaris_game::room::pet::packet::NameFault;
use polaris_protocol::{Packet, WriteError};
use polaris_server::badge::packet as badges;
use polaris_server::furniture::coloured;
use polaris_server::furniture::packet::things_are_new;
use polaris_server::pet::{Breed, packet as pets};
use polaris_server::shop::NewBadge;
use polaris_server::shop::notice::{self, Draw, Setback};

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_BUY_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/buy.txt").into());
    std::fs::read_to_string(path).unwrap()
}

fn answer(what: &str) -> Result<Packet, WriteError> {
    let (about, number) = what.rsplit_once(' ').unwrap_or((what, ""));
    if let Ok(number) = number.parse::<i32>() {
        return match (about, number) {
            ("failed", 0) => notice::setback(Setback::Failure),
            ("failed", _) => notice::setback(Setback::HasBadge),
            ("unavailable", 0) => notice::setback(Setback::Forbidden),
            ("unavailable", 1) => notice::setback(Setback::ForTheClub),
            ("unavailable", _) => notice::setback(Setback::Told),
            ("effect", lasts) => notice::effect(12, lasts),
            ("badge", owners) => badges::new(&NewBadge {
                id: 5,
                code: "ACH_1".to_owned(),
                owners,
            }),
            ("new", kind) => things_are_new(&[(kind, vec![3, 4])]),
            ("name", number) => {
                let verdict = match number {
                    0 => Ok(()),
                    1 => Err(NameFault::TooLong),
                    2 => Err(NameFault::TooShort),
                    3 => Err(NameFault::BadCharacters),
                    _ => Err(NameFault::Unseemly),
                };
                pets::name_checked(verdict, "Zoë")
            }
            _ => panic!("nobody is told of {what}"),
        };
    }
    match what {
        "sold out" => notice::sold_out(),
        "too poor" => notice::too_poor(true, false, 5),
        "done" => notice::done(),
        "drawn later" => notice::drawn_later("rare_ë"),
        "won" => notice::drawn("rare_ë", Draw::Won),
        "lost" => notice::drawn("rare_ë", Draw::Lost),
        "bubble" => notice::bubble(300),
        "badge notice" => notice::badge_notice("ACH_1", "Got it"),
        "remark" => notice::remark("Have it"),
        "new" => things_are_new(&[]),
        "breeds" => pets::breeds(
            "a0 pet3",
            &[&Breed {
                species: 3,
                colours: (4, 5),
                has_colours: (true, false),
                is_for_the_club: true,
            }],
        ),
        other => panic!("nobody is told of {other}"),
    }
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn whoever_buys_something_is_told_the_same() {
    let golden = golden();
    let lines = golden.lines().filter(|line| !line.starts_with('#'));
    let mut count = 0;
    for line in lines {
        let (what, expected) = line.split_once('\t').unwrap();
        let answer = match what.strip_prefix("colour ") {
            Some(piece) => {
                let (name, asked) = piece.split_once('/').unwrap();
                coloured(name, asked)
            }
            None => hex(&answer(what).unwrap()),
        };
        assert_eq!(answer, expected, "{what}");
        count += 1;
    }
    assert_eq!(count, 80);
}
