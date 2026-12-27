//! Boxes that two people open together, and trophies that somebody writes on.

use std::sync::Arc;

use polaris_game::furniture::{Cracks, FloorItem, ItemId, Owner};
use polaris_game::{
    Arrangement, Command, Direction, Entry, Objection, Pair, Rights, Room, Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const BOX: ItemId = ItemId::new(5);
const KEY: ItemId = ItemId::new(6);

fn thing(kind: &str, id: ItemId, owner: i32, name: &str) -> FloorItem {
    let mut item = item(kind, id, "");
    item.owner = Owner {
        id: owner,
        ..item.owner
    };
    name.clone_into(&mut Arc::make_mut(&mut item.definition).name);
    let x = if id == BOX { 2 } else { 3 };
    FloorItem {
        item,
        position: at(x, 0),
        rotation: Direction::North,
        z: 0.0,
    }
}

/// A box of the first user and a key of the second, who are both there if this is so.
fn both(key: &str, is_there: bool) -> (Room<Ear>, Pages, [VisitId; 2], [Ear; 2]) {
    let things = [
        thing("mystery_box", BOX, 1, "mystery_box_red"),
        thing("mystery_key", KEY, 2, key),
    ];
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new(things, [], false));
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    let (other, their_ear) = enter(&mut room, if is_there { 2 } else { 3 }, Rights::None);
    pages.take_all();
    (room, pages, [one, other], [ear, their_ear])
}

fn news(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let news = entries.map(|entry| match entry {
        Entry::Unlocked(pair) => format!("{} by {}", pair.casket.get(), pair.key.get()),
        Entry::Objected(_, why) => format!("{why:?}"),
        other => format!("{other:?}"),
    });
    news.collect()
}

const PAIR: Pair = Pair {
    casket: BOX,
    owner: 1,
    key: KEY,
    keeper: 2,
    colour: Some("red"),
};

#[test]
fn a_box_is_opened_by_whoever_has_not_asked() {
    let (mut room, pages, [one, other], [ear, their_ear]) = both("mystery_key_red", true);
    for (asks, answers, with) in [(one, other, KEY), (other, one, BOX), (one, other, BOX)] {
        ear.take();
        their_ear.take();
        room.apply(Command::Use(asks, BOX));
        assert_eq!(ear.take(), ["a box waits"]);
        assert_eq!(their_ear.take(), ["a box waits"]);
        room.apply(Command::Use(asks, BOX));
        assert_eq!(news(&pages), [""; 0], "it is for the other to answer");
        room.apply(Command::Use(answers, with));
        assert_eq!(news(&pages), ["5 by 6"]);
        room.apply(Command::PickUp(one, BOX));
        assert_eq!(news(&pages), [""; 0], "the hotel is at it");
        room.apply(Command::Unlocked(PAIR, false));
        assert_eq!(ear.take(), ["a box waits no more"]);
    }
    room.apply(Command::Unlocked(PAIR, true));
    let mut heard = ear.take();
    heard.retain(|what| what.starts_with("picked up"));
    assert_eq!(heard, ["picked up 5", "picked up 6"]);
}

#[test]
fn a_box_needs_a_key_of_its_colour_and_whoever_has_it() {
    let (mut room, pages, [one, other], _) = both("mystery_key_blue", true);
    room.apply(Command::Use(one, BOX));
    room.apply(Command::Use(other, BOX));
    room.apply(Command::Use(other, KEY));
    room.apply(Command::Use(one, KEY));
    let why = [
        Objection::NoKeyFits { is_theirs: true },
        Objection::NoKeyFits { is_theirs: false },
        Objection::NoBoxWaits,
    ];
    assert_eq!(news(&pages), why.map(|why| format!("{why:?}")));

    let (mut room, pages, [one, _], _) = both("mystery_key_red", false);
    room.apply(Command::Use(one, BOX));
    assert_eq!(news(&pages), ["OtherIsMissing"]);
}

#[test]
fn a_box_does_not_wait_for_ever() {
    let (mut room, pages, [one, other], [ear, their_ear]) = both("mystery_key_red", true);
    room.apply(Command::Use(one, BOX));
    their_ear.take();
    room.apply(Command::CancelMystery(other));
    assert_eq!(their_ear.take(), ["a box waits no more"]);

    room.apply(Command::Use(one, BOX));
    ear.take();
    for _ in 0..122 {
        tick(&mut room);
    }
    assert!(ear.take().contains(&"a box waits no more".to_owned()));
    room.apply(Command::Use(other, KEY));
    assert_eq!(news(&pages), ["NoBoxWaits"]);
}

#[test]
fn somebody_writes_on_a_trophy_of_theirs_once() {
    let trophy = thing("trophy", BOX, 1, "prize_trophy");
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new([trophy], [], false));
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    let (other, _) = enter(&mut room, 2, Rights::None);
    pages.take_all();
    ear.take();
    room.apply(Command::Engrave(other, BOX, "mine".to_owned()));
    assert_eq!(news(&pages).len(), 0);
    room.apply(Command::Engrave(one, BOX, "first".to_owned()));
    room.apply(Command::Engrave(one, BOX, "second".to_owned()));
    assert_eq!(news(&pages).len(), 1);
    assert!(ear.take().contains(&"item 5: first".to_owned()));
}

#[test]
fn a_trophy_that_is_still_wrapped_opens_with_what_somebody_writes() {
    for (name, opens) in [("mysterytrophy", true), ("egg", false)] {
        let mut wrapped = thing("crackable", BOX, 1, name);
        Arc::make_mut(&mut wrapped.item.definition).service.cracks = Some(Cracks {
            blows: 10,
            prizes: vec![(9, 1)],
            ..Cracks::default()
        });
        let things = Arrangement::new([wrapped], [], false);
        let (mut room, pages) = furnished(Settings::default(), things);
        let (one, _) = enter(&mut room, 1, Rights::Owner);
        pages.take_all();
        for _ in 0..2 {
            room.apply(Command::Engrave(one, BOX, "well done".to_owned()));
        }
        let broken = pages.take_all().into_iter().map(|entry| match entry {
            Entry::Broken(broken) => (broken.prize, broken.text),
            other => panic!("nothing else happens here: {other:?}"),
        });
        let broken: Vec<_> = broken.collect();
        let is_right = [(Some(9), Some("well done".to_owned()))];
        assert_eq!(broken, if opens { &is_right[..] } else { &[] });
    }
}
