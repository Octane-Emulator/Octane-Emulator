//! Plants that grow when somebody waters them.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use polaris_game::furniture::{FloorItem, Growth, packet};
use polaris_game::{
    Arrangement, Command, Direction, Entry, ItemId, Placement, Plant, Position, Rights, Room,
    Settings, VisitId,
};
use polaris_protocol::PacketReader;
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, settle, tick};

const PLANT: ItemId = ItemId::new(5);
const DAY: i64 = 24 * 60 * 60;

fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(since.as_secs()).unwrap()
}

/// A plant with three looks before its last, which grows twice and is dead in the last.
fn plant(id: ItemId) -> polaris_game::Item {
    let mut plant = item("plants", id, "0");
    Arc::make_mut(&mut plant.definition).states = 4;
    plant
}

/// A room with a plant that was watered so many seconds ago, and has grown so often. Whoever owns it has a watering can
/// if `has_can`, and stands so far from the plant.
fn garden(ago: i64, grown: i32, squares: u16, has_can: bool) -> (Room<Ear>, Pages, VisitId, Ear) {
    let bed = FloorItem {
        item: plant(PLANT),
        position: at(4, 1),
        rotation: Direction::North,
        z: 0.0,
    };
    let (room, pages) = furnished(Settings::default(), Arrangement::new([bed], [], false));
    let known = Plant {
        grown,
        watered_at: now() - ago,
        is_dead: false,
    };
    let mut room = room.with_plants(&HashMap::from([(PLANT, known)]));
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    settle(&mut room, one, at(4 - squares, 1));
    if has_can {
        room.apply(Command::Order(one, polaris_game::Order::Wear(192)));
    }
    pages.take_all();
    ear.take();
    (room, pages, one, ear)
}

/// How far plants are, as it was written down.
fn grown(pages: &Pages) -> Vec<Option<(i32, bool)>> {
    let entries = pages.take_all().into_iter();
    let plants = entries.filter_map(|entry| match entry {
        Entry::Grown(_, plant) => Some(plant.map(|plant| (plant.grown, plant.is_dead))),
        _ => None,
    });
    plants.collect()
}

#[test]
fn a_plant_grows_when_it_is_watered_and_not_before_it_is_thirsty() {
    for (ago, squares, has_can, right) in [
        (1800, 1, true, vec![Some((1, false))]),
        (1700, 1, true, vec![]),
        (1800, 2, true, vec![]),
        (1800, 1, false, vec![]),
    ] {
        let (mut room, pages, one, _) = garden(ago, 0, squares, has_can);
        room.apply(Command::Click(one, PLANT));
        room.apply(Command::Use(one, PLANT));
        assert_eq!(grown(&pages), right, "{ago} {squares} {has_can}");
    }
}

#[test]
fn a_watering_can_is_in_hand_for_half_a_minute() {
    for (cycles, right) in [(59, vec![Some((1, false))]), (60, vec![])] {
        let (mut room, pages, one, _) = garden(1800, 0, 1, false);
        let can = Box::new(item("water_can", ItemId::new(6), "0"));
        let place = Placement::Floor(at(1, 2), Direction::North);
        room.apply(Command::Place(one, can, place));
        room.apply(Command::Use(one, ItemId::new(6)));
        for _ in 0..cycles {
            tick(&mut room);
        }
        room.apply(Command::Click(one, PLANT));
        assert_eq!(grown(&pages), right, "{cycles}");
    }
}

#[test]
fn a_plant_does_not_grow_for_ever() {
    let (mut room, pages, one, _) = garden(2000, 2, 1, true);
    room.apply(Command::Click(one, PLANT));
    assert_eq!(grown(&pages), [Some((2, false))]);
}

#[test]
fn a_plant_dies_when_nobody_waters_it_and_nothing_brings_it_back() {
    let (mut room, pages, one, _) = garden(DAY - 100, 1, 1, true);
    tick(&mut room);
    assert_eq!(grown(&pages), []);

    let (mut room, pages, _, _) = garden(DAY - 1, 1, 1, false);
    let until = std::time::Instant::now() + std::time::Duration::from_secs(9);
    let mut dead = Vec::new();
    while dead.is_empty() && std::time::Instant::now() < until {
        tick(&mut room);
        dead = grown(&pages);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(dead, [Some((1, true))]);
    room.apply(Command::Click(one, PLANT));
    assert_eq!(grown(&pages), []);
}

#[test]
fn a_plant_that_is_put_down_is_new_and_one_that_is_taken_away_is_forgotten() {
    let (mut room, pages, one, _) = garden(100, 2, 1, false);
    room.apply(Command::PickUp(one, PLANT));
    let entries = pages.take_all();
    let [Entry::Grown(_, None), Entry::PickedUp(_, taken)] = entries.as_slice() else {
        panic!("{entries:?}")
    };
    assert_eq!((taken.state.as_str(), taken.growth), ("0", None));
    let place = Placement::Floor(Position::new(4, 1), Direction::North);
    room.apply(Command::Place(one, taken.clone(), place));
    assert_eq!(grown(&pages), [Some((0, false))]);
}

#[test]
fn nothing_is_left_of_a_dead_plant_that_is_taken_away() {
    for at_once in [false, true] {
        let bed = FloorItem {
            item: plant(PLANT),
            position: at(4, 1),
            rotation: Direction::North,
            z: 0.0,
        };
        let (room, pages) = furnished(Settings::default(), Arrangement::new([bed], [], false));
        let dead = Plant {
            grown: 1,
            watered_at: 1,
            is_dead: true,
        };
        let mut room = room.with_plants(&HashMap::from([(PLANT, dead)]));
        let (one, _) = enter(&mut room, 1, Rights::Owner);
        pages.take_all();
        room.apply(if at_once {
            Command::PickAll(one)
        } else {
            Command::PickUp(one, PLANT)
        });
        let entries = pages.take_all();
        let discarded = entries
            .iter()
            .any(|entry| matches!(entry, Entry::Discarded(item) if *item == PLANT));
        assert!(discarded, "{entries:?}");
        let is_back = |entry: &Entry| match entry {
            Entry::Cleared(items) => !items.is_empty(),
            Entry::PickedUp(..) => true,
            _ => false,
        };
        assert!(!entries.iter().any(is_back), "{entries:?}");
    }
}

#[test]
fn a_plant_nobody_knows_of_has_just_been_put_there() {
    let bed = FloorItem {
        item: plant(PLANT),
        position: at(4, 1),
        rotation: Direction::North,
        z: 0.0,
    };
    let (room, pages) = furnished(Settings::default(), Arrangement::new([bed], [], false));
    let _room = room.with_plants(&HashMap::new());
    assert_eq!(grown(&pages), [Some((0, false))]);
}

#[test]
fn a_client_is_told_how_long_a_plant_has() {
    let mut item = plant(PLANT);
    item.growth = Some(Growth {
        thirsty_in: 12,
        dies_in: -1,
    });
    let packet = packet::floor_item_changed(&FloorItem {
        item,
        position: at(4, 1),
        rotation: Direction::North,
        z: 0.0,
    })
    .unwrap();
    let mut body = PacketReader::new(&packet.frame()[6..]);
    for _ in 0..5 {
        body.read_i32().unwrap();
    }
    for _ in 0..2 {
        body.read_string().unwrap();
    }
    body.read_i32().unwrap();
    assert_eq!(body.read_i32().unwrap(), 7);
    assert_eq!(body.read_string().unwrap(), "0");
    assert_eq!([(); 2].map(|()| body.read_i32().unwrap()), [12, -1]);
}
