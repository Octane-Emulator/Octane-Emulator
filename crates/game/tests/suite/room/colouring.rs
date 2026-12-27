//! Giving furniture another colour.

use std::sync::Arc;

use polaris_game::furniture::{FloorItem, ItemId};
use polaris_game::{
    Arrangement, ColourReach, Command, Direction, Entry, Rights, Room, Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const RED: [u8; 3] = [255, 0, 0];
const BLUE: [u8; 3] = [0, 0, 255];

/// Things 5 to 9: two red and one blue of one kind, then a red one of another, and one that comes in no colour.
fn colours() -> (Room<Ear>, Pages, VisitId, Ear) {
    let block = |id: i32, kind: i32, colour| {
        let behaviour = if id == 9 { "default" } else { "recolorable" };
        let mut item = item(behaviour, ItemId::new(id), "1");
        let definition = Arc::make_mut(&mut item.definition);
        (definition.id, definition.states) = (kind, 3);
        definition.service.colours = vec![RED, BLUE, [1, 2, 3]];
        item.colour = colour;
        FloorItem {
            item,
            position: at(u16::try_from(id - 5).unwrap(), 0),
            rotation: Direction::North,
            z: 0.0,
        }
    };
    let things = [
        block(5, 1, Some(RED)),
        block(6, 1, Some(RED)),
        block(7, 1, Some(BLUE)),
        block(8, 2, Some(RED)),
        block(9, 1, None),
    ];
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new(things, [], false));
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    ear.take();
    (room, pages, one, ear)
}

fn saved(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let saved = entries.map(|entry| match entry {
        Entry::Changed(record) => format!("{} {}", record.id.get(), record.state),
        other => format!("{other:?}"),
    });
    let mut saved: Vec<String> = saved.collect();
    saved.sort_unstable();
    saved
}

fn paint(room: &mut Room<Ear>, who: VisitId, id: i32, reach: i32, colour: [i32; 3]) {
    let reach = ColourReach::from_wire(reach);
    room.apply(Command::Recolour(who, ItemId::new(id), reach, colour));
}

#[test]
fn as_much_gets_a_colour_as_somebody_asks_for() {
    let all: [(i32, &[&str]); 5] = [
        (0, &["5 1|1,2,3"]),
        (1, &["5 1|1,2,3", "6 1|1,2,3", "8 1|1,2,3"]),
        (2, &["5 1|1,2,3", "6 1|1,2,3", "7 1|1,2,3"]),
        (3, &["5 1|1,2,3", "6 1|1,2,3"]),
        (4, &["5 1|1,2,3"]),
    ];
    for (reach, changed) in all {
        let (mut room, pages, one, ear) = colours();
        paint(&mut room, one, 5, reach, [1, 2, 3]);
        assert_eq!(saved(&pages), changed, "{reach}");
        assert_eq!(ear.take(), [format!("{} painted 1,2,3", changed.len())]);
    }
}

#[test]
fn what_is_of_a_colour_already_is_left_alone() {
    let (mut room, pages, one, ear) = colours();
    paint(&mut room, one, 5, 0, [255, 0, 0]);
    assert_eq!(ear.take(), [""; 0]);
    paint(&mut room, one, 5, 2, [0, 0, 255]);
    assert_eq!(saved(&pages), ["5 1|0,0,255", "6 1|0,0,255"]);
    // It takes two seconds before they may again, which is only so after more than one.
    paint(&mut room, one, 5, 0, [1, 2, 3]);
    assert_eq!(saved(&pages), [""; 0]);
    for _ in 0..4 {
        tick(&mut room);
    }
    paint(&mut room, one, 5, 0, [1, 2, 3]);
    paint(&mut room, one, 5, 0, [255, 0, 0]);
    assert_eq!(saved(&pages), ["5 1|1,2,3", "5 1|255,0,0"]);
}

#[test]
fn nothing_gets_a_colour_it_does_not_come_in() {
    let (mut room, pages, one, ear) = colours();
    let (other, their_ear) = enter(&mut room, 2, Rights::None);
    ear.take();
    their_ear.take();
    pages.take_all();
    paint(&mut room, one, 5, 0, [9, 9, 9]);
    paint(&mut room, one, 5, 0, [256, 0, 0]);
    paint(&mut room, one, 9, 0, [1, 2, 3]);
    paint(&mut room, one, 99, 0, [1, 2, 3]);
    paint(&mut room, other, 5, 0, [1, 2, 3]);
    let why = |why: &str| format!("not painted: {why}");
    let told = [
        "no_such_color",
        "no_such_color",
        "not_recolorable",
        "not_found",
    ];
    assert_eq!(ear.take(), told.map(why));
    assert_eq!(their_ear.take(), [why("no_rights")]);
    assert_eq!(saved(&pages), [""; 0]);
}

#[test]
fn what_has_a_colour_keeps_it_when_it_is_used() {
    let (mut room, pages, one, ear) = colours();
    room.apply(Command::Use(one, ItemId::new(5)));
    assert_eq!(saved(&pages), ["5 2|255,0,0"]);
    assert_eq!(ear.take()[0], "item 5 is 2");
}
