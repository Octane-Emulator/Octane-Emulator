//! What clients are told who build at a height of their own or rent, held to what the emulator's own classes
//! answered.

use polaris_game::ItemId;
use polaris_game::room::packet::level;
use polaris_server::furniture::rental::{Price, price};
use polaris_server::room::packet::build_height;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_BUILDING_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/building.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

#[test]
#[ignore = "building.txt is made, and is still to be put into tests/golden by hand"]
fn building_and_renting_are_as_the_emulator_has_them() {
    let golden = golden();
    let mut lines = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.rsplit_once('\t').unwrap();
        let (subject, rest) = what.split_once(' ').unwrap_or((what, ""));
        let ours = match subject {
            "available" => build_height(rest == "true", (0, 80)),
            "level" => level(ItemId::new(77), rest.parse().unwrap()),
            "price" => {
                let mut rest = rest.splitn(3, ' ');
                let mut next = || rest.next().unwrap();
                price(&Price {
                    hangs: next() == "true",
                    is_for_good: next() == "true",
                    name: next(),
                    credits: 3,
                    points: 2,
                    currency: 5,
                })
            }
            // It is held to this beside what writes it, in the room.
            "rolled" => continue,
            other => panic!("{other}"),
        };
        assert_eq!(hex(&ours.unwrap()), right, "{what}");
        lines += 1;
    }
    assert_eq!(lines, 18);
}
