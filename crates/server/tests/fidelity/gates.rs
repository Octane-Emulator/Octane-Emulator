//! What furniture of a group shows and whom gates for costumes let through, held to what the emulator's own classes
//! answered.

use std::sync::Arc;

use polaris_game::furniture::{Crest, CrestLook, FloorItem, Limited, Service, packet};
use polaris_game::room::packet::gate_is_for_the_club;
use polaris_game::{Direction, Item, Position};
use polaris_server::sample;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_GATES_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/gates.txt").into());
    std::fs::read_to_string(path).unwrap()
}

/// A thing of a group, by the number of that, how many there are of it and its state. There is only group 5.
fn furniture(what: &str) -> String {
    let parts: Vec<&str> = what.split('/').collect();
    let guild: i32 = parts[0].parse().unwrap();
    let look = CrestLook {
        badge: "b00102s01138é".to_owned(),
        colours: ("c0ffee".to_owned(), "b0bb1e".to_owned()),
    };
    let item = Item {
        // What is stored without a state is in the first from the moment it is read.
        state: if parts[2].is_empty() { "0" } else { parts[2] }.to_owned(),
        limited: (parts[1] != "0").then_some(Limited { number: 4, of: 9 }),
        crest: Some(Arc::new(Crest {
            guild,
            look: (guild == 5).then_some(look),
        })),
        ..sample::item(77, 1)
    };
    let item = FloorItem {
        item,
        position: Position::new(0, 0),
        rotation: Direction::North,
        z: 0.0,
    };
    hex(&packet::item_states(&[&item]).unwrap())
}

/// The effects a gate opens for of which this is said.
fn costumes(details: &str) -> String {
    let service = Service {
        costumes: Service::costumes(details),
        ..Service::default()
    };
    let open = (-1..200).filter(|&effect| service.admits(effect));
    open.map(|effect| effect.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

#[test]
#[ignore = "gates.txt is made, and is still to be put into tests/golden by hand"]
fn gates_and_furniture_of_a_group_are_as_the_emulator_has_them() {
    let golden = golden();
    let mut lines = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        let ours = match what.split_once(' ') {
            Some(("furniture", what)) => furniture(what),
            Some(("costumes", details)) => costumes(details),
            _ => hex(&gate_is_for_the_club().unwrap()),
        };
        assert_eq!(ours, right, "{what}");
        lines += 1;
    }
    assert_eq!(lines, 35);
}
