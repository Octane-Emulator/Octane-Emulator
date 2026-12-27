//! Furniture that shows more than a number, held to what the emulator's own classes answered.

use std::sync::Arc;

use polaris_game::Position;
use polaris_game::floor::Direction;
use polaris_game::furniture::details::{Details, dressed};
use polaris_game::furniture::{
    Definition, Drawing, FloorItem, Item, ItemId, Kind, Limited, Mount, Owner, Service, Shown,
    Stage, packet,
};
use polaris_game::room::packet as room_packet;
use polaris_protocol::Packet;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_DETAILS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/details.txt").into()
    });
    std::fs::read_to_string(path).unwrap()
}

fn hex(packet: &Packet) -> String {
    use std::fmt::Write;
    packet.frame().iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").unwrap();
        hex
    })
}

fn item(kind: &str, is_limited: bool, state: &str) -> FloorItem {
    let item = Item {
        id: ItemId::new(77),
        definition: Arc::new(Definition {
            id: 1,
            sprite: 9,
            name: "thing".to_owned(),
            mount: Mount::Floor,
            width: 1,
            length: 1,
            height: 0.0,
            heights: Vec::new(),
            allows_stacking: true,
            allows_walking: false,
            allows_sitting: false,
            allows_lying: false,
            is_invisible: false,
            states: 1,
            kind: Kind::named(kind),
            service: Service::default(),
            drawing: Drawing::default(),
        }),
        owner: Owner {
            id: 1,
            name: "Ada".into(),
        },
        state: if state.is_empty() { "0" } else { state }.to_owned(),
        limited: is_limited.then_some(Limited { number: 7, of: 50 }),
        rented_for: -1,
        allows_underpass: false,
        stage: Stage::default(),
        leads_to: None,
        crest: None,
    };
    FloorItem {
        item,
        position: Position::new(2, 3),
        rotation: Direction::South,
        z: 0.0,
    }
}

/// The settings something comes to have once somebody has changed one of them.
fn set(kind: &str, state: &str, said: &str) -> String {
    let Shown::Details(Details::Values(values)) = Kind::named(kind).shown else {
        panic!("{kind} has settings")
    };
    let (name, value) = said.split_once('=').unwrap();
    let said = [(name.to_owned(), value.trim().to_owned())];
    let state = if state.is_empty() { "0" } else { state };
    let changed = values.changed(state, &said, "b.com, c.nl,");
    changed.unwrap_or_else(|| "refused".to_owned())
}

#[test]
#[ignore = "details.txt is made, and is still to be put into tests/golden by hand"]
fn what_furniture_shows_is_as_the_emulator_has_it() {
    let mut wrong = Vec::new();
    let mut lines = 0;
    for line in golden().lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        let (what, right) = (what.replace('~', "\t"), right.replace('~', "\t"));
        let (subject, rest) = what.split_once(' ').unwrap();
        let ours = match subject {
            // The emulator loses its connection over a state like this, or sends nothing.
            "shows" if right == "fails" => continue,
            "shows" => {
                let mut rest = rest.splitn(3, ' ');
                let mut next = || rest.next().unwrap();
                let item = item(next(), next() == "true", next());
                hex(&packet::floor_item_changed(&item).unwrap())
            }
            "sets" => {
                let (kind, rest) = rest.split_once(' ').unwrap();
                let (state, said) = rest.split_once('|').unwrap();
                set(kind, state, said)
            }
            "wears" => {
                let (figure, clothes) = rest.split_once('|').unwrap();
                dressed(figure, clothes).unwrap_or_else(|| "null".to_owned())
            }
            _ => {
                let id = ItemId::new(77);
                let packet = match what.as_str() {
                    "lock begins true" => room_packet::lock_begins(id, true),
                    "lock begins false" => room_packet::lock_begins(id, false),
                    "lock is agreed" => room_packet::lock_is_agreed(id),
                    "lock is done" => room_packet::lock_is_done(id),
                    "room maker" => room_packet::room_maker(),
                    other => panic!("{other}"),
                };
                hex(&packet.unwrap())
            }
        };
        if ours != right {
            wrong.push(format!("{what}\n  ours  {ours}\n  right {right}"));
        }
        lines += 1;
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(lines > 280, "{lines} lines");
}
