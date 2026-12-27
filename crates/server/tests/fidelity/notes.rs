//! What clients are told of notes on the walls, held to what the emulator's own classes answered.

use std::sync::Arc;

use polaris_game::furniture::{Definition, Kind, Mount, Owner, WallItem, WallPlace, note, packet};
use polaris_game::room::packet::leave_a_note;
use polaris_game::{Item, ItemId};
use polaris_server::sample;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_NOTES_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/notes.txt").into());
    std::fs::read_to_string(path).unwrap()
}

fn hanging(state: &str) -> WallItem {
    let item = sample::item(77, 1);
    let definition = Definition {
        sprite: 9,
        mount: Mount::Wall,
        allows_stacking: true,
        allows_walking: false,
        allows_sitting: false,
        allows_lying: false,
        is_invisible: false,
        kind: Kind::named("postit"),
        ..(*item.definition).clone()
    };
    WallItem {
        item: Item {
            definition: Arc::new(definition),
            // One that is kept with nothing in it is read as this.
            state: if state.is_empty() {
                "0".to_owned()
            } else {
                state.replace('~', "\t")
            },
            owner: Owner {
                id: 1,
                name: "Ada".into(),
            },
            ..item
        },
        place: WallPlace::parse(":w=1,2 l=3,4 l").unwrap(),
    }
}

#[test]
#[ignore = "notes.txt is made, and is still to be put into tests/golden by hand"]
fn notes_are_as_the_emulator_has_them() {
    let golden = golden();
    let mut lines = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.rsplit_once('\t').unwrap();
        let (subject, state) = what.split_once(' ').unwrap_or((what, ""));
        let note = hanging(state);
        let ours = match subject {
            "hung" => hex(&packet::wall_item_added(&note).unwrap()),
            "changed" => hex(&packet::wall_item_changed(&note).unwrap()),
            // One that says too little is in its first colour from the moment it is read.
            "read" if state.len() < 6 => hex(&packet::note(&hanging("FFFF33").item).unwrap()),
            "read" => hex(&packet::note(&note.item).unwrap()),
            "torn" => hex(&packet::wall_item_removed(&note).unwrap()),
            "left" => hex(&leave_a_note(Some(ItemId::new(77))).unwrap()),
            "commands" => hex(&leave_a_note(None).unwrap()),
            _ => note::colour(state).map_or("custom", |_| "known").to_owned(),
        };
        assert_eq!(ours, right, "{what}");
        lines += 1;
    }
    assert_eq!(lines, 41);
}
