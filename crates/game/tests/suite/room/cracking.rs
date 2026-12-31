//! Things that people strike until they break.

use std::sync::Arc;

use octane_game::furniture::{Cracks, FloorItem, Item, ItemId};
use octane_game::{
    Adorning, Arrangement, Broken, Command, Direction, Entry, Position, Rights, Room, Settings,
    VisitId,
};
use octane_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const EGG: ItemId = ItemId::new(5);
const PRIZE: ItemId = ItemId::new(9);

/// Something of the first user's that breaks after three blows.
fn egg(kind: &str, state: &str, change: impl FnOnce(&mut Cracks)) -> FloorItem {
    let mut item = item(kind, EGG, state);
    let definition = Arc::make_mut(&mut item.definition);
    definition.states = 7;
    let mut cracks = Cracks {
        blows: 3,
        prizes: vec![(40, 1)],
        ..Cracks::default()
    };
    change(&mut cracks);
    definition.service.cracks = Some(cracks);
    FloorItem {
        item,
        position: at(2, 1),
        rotation: Direction::North,
        z: 0.0,
    }
}

fn room(settings: Settings, egg: FloorItem) -> (Room<Ear>, Pages) {
    furnished(settings, Arrangement::new([egg], [], false))
}

fn strike(room: &mut Room<Ear>, visit: VisitId, times: u32) {
    for _ in 0..times {
        room.apply(Command::Use(visit, EGG));
    }
}

/// Which states were written down, and what was broken.
fn written(pages: &Pages) -> (Vec<String>, Vec<Broken>) {
    let (mut states, mut broken) = (Vec::new(), Vec::new());
    for entry in pages.take_all() {
        match entry {
            Entry::Changed(record) => states.push(record.state),
            Entry::Broken(what) => broken.push(what),
            _ => {}
        }
    }
    (states, broken)
}

fn beside(room: &mut Room<Ear>, visit: VisitId, to: Position) {
    room.apply(Command::Walk(visit, to));
    for _ in 0..6 {
        tick(room);
    }
}

fn prize() -> Item {
    item("default", PRIZE, "")
}

#[test]
fn an_egg_breaks_after_enough_blows_and_what_is_in_it_stands_there() {
    let (mut room, pages) = room(Settings::default(), egg("crackable", "0", |_| {}));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    beside(&mut room, visit, at(1, 1));
    ear.take();
    strike(&mut room, visit, 5);
    let (states, broken) = written(&pages);
    assert_eq!(states, ["1", "2", "3"], "it takes no more than three");
    assert_eq!(broken, []);
    // It is too late to take it back.
    room.apply(Command::PickUp(visit, EGG));
    tick(&mut room);
    tick(&mut room);
    assert_eq!(written(&pages).1, []);
    tick(&mut room);
    let (_, broken) = written(&pages);
    let [broken] = &broken[..] else {
        panic!("it breaks once: {broken:?}")
    };
    assert_eq!((broken.by, broken.finder, broken.prize), (1, 1, Some(40)));
    assert!(broken.is_for_the_room && !broken.is_mended);

    room.apply(Command::BreakUp(EGG, Some(Box::new(prize()))));
    let entries = pages.take_all();
    let [Entry::Changed(record)] = &entries[..] else {
        panic!("only the prize is written down: {entries:?}")
    };
    assert_eq!(record.id, PRIZE);
    strike(&mut room, visit, 1);
    assert_eq!(written(&pages), (vec![], vec![]), "it is gone");
}

#[test]
fn whoever_strikes_an_egg_from_afar_walks_there_first() {
    let (mut room, pages) = room(Settings::default(), egg("crackable", "0", |_| {}));
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    beside(&mut room, visit, at(4, 1));
    pages.take_all();
    strike(&mut room, visit, 1);
    assert_eq!(written(&pages).0, [""; 0]);
    for _ in 0..4 {
        tick(&mut room);
    }
    assert_eq!(written(&pages).0, ["1"]);
}

#[test]
fn an_egg_is_for_its_owner_and_a_master_for_everybody() {
    for (kind, struck) in [("crackable", false), ("crackable_master", true)] {
        let (mut room, pages) = room(Settings::default(), egg(kind, "2", |_| {}));
        let (other, _) = enter(&mut room, 2, Rights::Owner);
        beside(&mut room, other, at(1, 1));
        pages.take_all();
        strike(&mut room, other, 1);
        for _ in 0..3 {
            tick(&mut room);
        }
        let (states, broken) = written(&pages);
        assert_eq!(!states.is_empty(), struck, "{kind}");
        if struck {
            assert_eq!((broken[0].by, broken[0].finder), (2, 2));
            assert!(broken[0].is_mended && !broken[0].is_for_the_room);
            room.apply(Command::BreakUp(EGG, None));
            assert_eq!(written(&pages).0, ["0"], "it is whole again");
            strike(&mut room, other, 1);
            assert_eq!(written(&pages).0, ["1"]);
        }
    }
}

#[test]
fn a_box_with_time_in_a_club_is_opened_from_anywhere_and_some_eggs_want_a_costume() {
    let boxed = egg("crackable_subscription_box", "0", |cracks| cracks.blows = 1);
    let (mut one, pages) = room(Settings::default(), boxed);
    let (visit, _) = enter(&mut one, 1, Rights::Owner);
    strike(&mut one, visit, 1);
    assert_eq!(written(&pages).0, ["1"]);

    let costumed = egg("crackable", "0", |cracks| cracks.costume = 12);
    let (mut room, pages) = room(Settings::default(), costumed);
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    beside(&mut room, visit, at(1, 1));
    pages.take_all();
    strike(&mut room, visit, 1);
    assert_eq!(written(&pages).0, [""; 0]);
}

#[test]
fn a_monster_gets_over_a_blow_and_comes_back_elsewhere_in_a_public_room() {
    let settings = Settings {
        is_public: true,
        ..Settings::default()
    };
    let (mut room, pages) = room(settings, egg("crackable_monster", "0", |_| {}));
    let (visit, _) = enter(&mut room, 2, Rights::None);
    beside(&mut room, visit, at(1, 1));
    strike(&mut room, visit, 1);
    // It is over the first at once, but that is not written down, and the next counts from there.
    tick(&mut room);
    tick(&mut room);
    strike(&mut room, visit, 2);
    assert_eq!(written(&pages).0, ["1", "2", "3"]);
    for _ in 0..3 {
        tick(&mut room);
    }
    let (_, broken) = written(&pages);
    assert_eq!(broken.len(), 1);
    assert!(broken[0].is_mended && broken[0].is_for_the_room);
    room.apply(Command::BreakUp(EGG, Some(Box::new(prize()))));
    let (states, _) = written(&pages);
    assert_eq!(states, ["0", ""]);
}

#[test]
fn what_is_broken_is_not_lost_when_the_room_goes_nor_when_it_is_cleared() {
    for is_cleared in [false, true] {
        let (mut room, pages) = room(Settings::default(), egg("crackable", "2", |_| {}));
        let (visit, _) = enter(&mut room, 1, Rights::Owner);
        beside(&mut room, visit, at(1, 1));
        strike(&mut room, visit, 1);
        if is_cleared {
            room.apply(Command::PickAll(visit));
        }
        drop(room);
        assert_eq!(written(&pages).1.len(), 1, "cleared: {is_cleared}");
    }
}

#[test]
fn what_is_broken_stays_when_the_area_it_was_built_in_closes() {
    let mut area = item("buildarea", ItemId::new(6), "0");
    area.owner.id = 1;
    let area = FloorItem {
        item: area,
        ..egg("crackable", "0", |_| {})
    };
    let egg = egg("crackable", "2", |_| {});
    let builders = egg.item.owner.name.to_string();
    let (mut room, pages) = furnished(
        Settings::default(),
        Arrangement::new([egg, area], [], false),
    );
    let (visit, _) = enter(&mut room, 1, Rights::Owner);
    beside(&mut room, visit, at(1, 1));
    let values = [
        ("tilesLeft", "1"),
        ("tilesRight", "1"),
        ("tilesFront", "1"),
        ("tilesBack", "1"),
        ("builders", &builders),
    ];
    let own = |(name, value): (&str, &str)| (name.to_owned(), value.to_owned());
    room.apply(Command::Adorn(
        visit,
        ItemId::new(6),
        Adorning::Set {
            values: values.map(own).to_vec(),
            may_advertise: false,
            may_link: false,
            hosts: String::new(),
            sign: None,
        },
    ));
    strike(&mut room, visit, 1);
    pages.take_all();
    room.apply(Command::PickUp(visit, ItemId::new(6)));
    let entries = pages.take_all();
    let went_back = |entry: &Entry| matches!(entry, Entry::Cleared(_));
    assert!(!entries.iter().any(went_back), "{entries:?}");
    drop(room);
    assert_eq!(written(&pages).1.len(), 1);
}
