//! Spaces that people rent to build in.

use std::sync::Arc;

use polaris_game::furniture::{FloorItem, Item, ItemId, Owner};
use polaris_game::{
    Arrangement, Command, Direction, Entry, Lease, Placement, Rights, Room, Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const SPACE: ItemId = ItemId::new(5);
const LAMP: ItemId = ItemId::new(6);

fn of(owner: i32, kind: &str, id: ItemId, state: &str) -> Item {
    let mut item = item(kind, id, state);
    Arc::make_mut(&mut item.definition).states = 2;
    item.owner = Owner {
        id: owner,
        ..item.owner
    };
    item
}

fn floor(item: Item, x: u8) -> FloorItem {
    FloorItem {
        item,
        position: at(x.into(), 0),
        rotation: Direction::North,
        z: 0.0,
    }
}

/// A space of the first user on the six squares from 2,0 to 4,1, with a lamp of the second in it and one beside it.
fn let_until(until: i32) -> (Room<Ear>, Pages, [VisitId; 2], [Ear; 2]) {
    let mut space = of(1, "rentable_space", SPACE, &format!("2:{until}"));
    let definition = Arc::make_mut(&mut space.definition);
    (definition.width, definition.length) = (3, 2);
    "hblooza_spacerent3x2".clone_into(&mut definition.name);
    let things = [
        floor(space, 2),
        floor(of(2, "default", LAMP, "0"), 2),
        floor(of(2, "default", ItemId::new(7), "0"), 1),
    ];
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new(things, [], false));
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    let (other, their_ear) = enter(&mut room, 2, Rights::None);
    pages.take_all();
    (room, pages, [one, other], [ear, their_ear])
}

fn news(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let news = entries.map(|entry| match entry {
        Entry::SpaceAsked(_, space) => {
            format!("asked {} for {}", space.lease.state(), space.price)
        }
        Entry::SpaceWanted(_, space) => format!("wanted {}", space.lease.state()),
        Entry::Vacated(item, tenant) => format!("{tenant} left {}", item.get()),
        Entry::Cleared(items) => format!("back {}", items[0].id.get()),
        Entry::Changed(record) => format!("{} is {}", record.id.get(), record.state),
        Entry::PickedUp(_, item) => format!("picked up {} as {}", item.id.get(), item.state),
        Entry::Placed(_, record) => format!("placed {}", record.id.get()),
        Entry::Refused(_, item) => format!("refused {}", item.get()),
        other => format!("{other:?}"),
    });
    news.collect()
}

#[test]
fn whoever_rents_a_space_may_furnish_it_and_nothing_else() {
    let (mut room, pages, [_, other], _) = let_until(i32::MAX);
    let spot = |x, y| Placement::Floor(at(x, y), Direction::North);
    let lamp = |id| Box::new(of(2, "default", ItemId::new(id), "0"));
    room.apply(Command::Place(other, lamp(8), spot(4, 1)));
    room.apply(Command::Place(other, lamp(9), spot(4, 2)));
    let roller = Box::new(of(2, "roller", ItemId::new(9), "0"));
    room.apply(Command::Place(other, roller, spot(4, 0)));
    assert_eq!(news(&pages), ["placed 8", "refused 9", "refused 9"]);
    // Nothing is moved into it from the rest of the room, or out of it.
    for (id, x, y) in [(6, 3, 1), (6, 1, 1), (7, 3, 0)] {
        let id = ItemId::new(id);
        room.apply(Command::Move(other, id, at(x, y), Direction::North));
    }
    assert_eq!(news(&pages), ["6 is 0"]);
}

#[test]
fn whoever_rents_a_space_uses_what_is_in_it() {
    let (mut room, pages, [_, other], _) = let_until(i32::MAX);
    room.apply(Command::Use(other, ItemId::new(7)));
    assert_eq!(news(&pages), [""; 0]);
    room.apply(Command::Use(other, LAMP));
    assert_eq!(news(&pages), ["6 is 1"]);

    let (mut room, pages, [_, other], _) = let_until(1);
    room.apply(Command::Use(other, LAMP));
    assert_eq!(news(&pages), [""; 0], "it is over");
}

#[test]
fn whoever_rented_a_space_has_back_what_they_had_in_it() {
    let over = ["back 6", "2 left 5", "5 is 0:0"];
    let (mut room, pages, ..) = let_until(1);
    tick(&mut room);
    assert_eq!(news(&pages), over);
    for _ in 0..4 {
        tick(&mut room);
    }
    assert_eq!(news(&pages), [""; 0], "it is over once");

    let (mut room, pages, [one, other], _) = let_until(i32::MAX);
    tick(&mut room);
    room.apply(Command::CancelSpace(other, SPACE));
    assert_eq!(news(&pages), [""; 0]);
    room.apply(Command::CancelSpace(one, SPACE));
    assert_eq!(news(&pages), [&over[..], &["asked 0:0 for 60"]].concat());

    let (mut room, pages, [one, _], _) = let_until(i32::MAX);
    room.apply(Command::PickUp(one, SPACE));
    let mut told = news(&pages);
    told.sort_unstable();
    assert_eq!(told, ["2 left 5", "back 6", "picked up 5 as 0:0"]);
}

#[test]
fn a_space_is_let_once_it_is_paid_for() {
    let (mut room, pages, [one, other], [ear, _]) = let_until(1);
    tick(&mut room);
    pages.take_all();
    room.apply(Command::Use(other, SPACE));
    room.apply(Command::AskSpace(other, SPACE));
    room.apply(Command::WantSpace(other, SPACE));
    room.apply(Command::WantSpace(other, LAMP));
    let asked = "asked 0:0 for 60";
    assert_eq!(news(&pages), [asked, asked, "wanted 0:0"]);
    ear.take();
    let lease = Lease {
        tenant: 2,
        until: i32::MAX,
    };
    room.apply(Command::LetSpace(SPACE, lease));
    assert_eq!(news(&pages), ["5 is 2:2147483647"]);
    assert!(
        ear.take()
            .iter()
            .any(|told| told.contains("item 5") || told.contains("moved 5"))
    );

    room.apply(Command::PickUp(one, SPACE));
    pages.take_all();
    room.apply(Command::LetSpace(SPACE, lease));
    assert_eq!(news(&pages), ["2 left 5"], "it was taken away meanwhile");
}
