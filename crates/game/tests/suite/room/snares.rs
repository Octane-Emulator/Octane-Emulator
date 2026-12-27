//! Furniture that does something with whoever steps onto it.

use std::sync::Arc;

use polaris_game::furniture::{FloorItem, ItemId};
use polaris_game::{
    Arrangement, Command, Direction, Entry, Gear, Item, Keys, Order, Position, Rights, Room,
    Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const THING: ItemId = ItemId::new(5);

fn thing(kind: &str, state: &str, change: impl FnOnce(&mut Item)) -> FloorItem {
    let mut item = item(kind, THING, state);
    Arc::make_mut(&mut item.definition).allows_walking = true;
    change(&mut item);
    FloorItem {
        item,
        position: at(3, 1),
        rotation: Direction::South,
        z: 0.0,
    }
}

fn has_effect(effect: i32) -> impl Fn(&mut Item) {
    move |item| Arc::make_mut(&mut item.definition).service.effect_on_women = effect
}

fn with(gear: Gear, thing: FloorItem) -> (Room<Ear>, Pages) {
    let settings = Settings {
        gear: Arc::new(gear),
        ..Settings::default()
    };
    furnished(settings, Arrangement::new([thing], [], false))
}

/// Has somebody walk to a square, and gives what is heard of effects and of the thing in so many cycles.
fn walk(room: &mut Room<Ear>, ear: &Ear, visit: VisitId, to: Position, cycles: u32) -> Vec<String> {
    ear.take();
    room.apply(Command::Walk(visit, to));
    pass(room, ear, cycles)
}

fn pass(room: &mut Room<Ear>, ear: &Ear, cycles: u32) -> Vec<String> {
    let mut heard = ear.take();
    for _ in 0..cycles {
        tick(room);
        heard.extend(ear.take());
    }
    heard.retain(|what| what.contains("wears") || what.contains("item 5"));
    heard
}

#[test]
fn a_trap_holds_people_and_then_they_wear_what_they_wore_before() {
    let gear = Gear {
        traps: [("trap".to_owned(), 2000)].into(),
        ..Gear::default()
    };
    let (mut room, _) = with(gear, thing("trap", "1", has_effect(12)));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Order(visit, Order::Wear(4)));
    let heard = walk(&mut room, &ear, visit, at(3, 1), 6);
    assert_eq!(heard, ["0 wears 12"]);
    // They cannot get out until it lets them.
    room.apply(Command::Walk(visit, at(1, 1)));
    let heard = pass(&mut room, &ear, 6);
    assert_eq!(heard, ["0 wears 0", "0 wears 4"]);
    // Coming out of it changes nothing.
    assert_eq!(walk(&mut room, &ear, visit, at(1, 1), 6), [""; 0]);
}

#[test]
fn a_trap_that_is_not_set_does_nothing() {
    let (mut room, _) = with(Gear::default(), thing("trap", "0", has_effect(12)));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    assert_eq!(walk(&mut room, &ear, visit, at(3, 1), 6), [""; 0]);
}

#[test]
fn whoever_is_on_a_slope_is_on_a_snowboard() {
    let (mut room, _) = with(Gear::default(), thing("snowboard_slope", "0", |_| {}));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    assert_eq!(walk(&mut room, &ear, visit, at(3, 1), 6), ["0 wears 97"]);
    assert_eq!(walk(&mut room, &ear, visit, at(1, 1), 6), ["0 wears 0"]);

    walk(&mut room, &ear, visit, at(3, 1), 6);
    room.apply(Command::PickUp(visit, THING));
    assert_eq!(pass(&mut room, &ear, 0), ["0 wears 0"]);
}

/// Which way somebody faces who has been told to look at a square above them.
fn looks_up(room: &mut Room<Ear>, ear: &Ear, visit: VisitId, x: u16) -> bool {
    ear.take();
    room.apply(Command::Look(visit, at(x, 0)));
    tick(room);
    ear.take().iter().any(|what| what.contains("facing 0"))
}

#[test]
fn one_faces_as_the_equipment_does_unless_the_hotel_says_otherwise() {
    for is_free in [false, true] {
        let gear = Gear {
            turns_freely: is_free
                .then(|| "gym_equipment".to_owned())
                .into_iter()
                .collect(),
            ..Gear::default()
        };
        let (mut room, _) = with(gear, thing("gym_equipment", "0", has_effect(30)));
        let (visit, ear) = enter(&mut room, 1, Rights::Owner);
        let heard = walk(&mut room, &ear, visit, at(3, 1), 6);
        assert_eq!(heard, ["0 wears 30", "0 wears 30", "item 5 is 1"]);
        assert_eq!(looks_up(&mut room, &ear, visit, 3), is_free);

        let heard = walk(&mut room, &ear, visit, at(1, 1), 6);
        assert_eq!(heard, ["0 wears 0", "item 5 is 0"]);
        assert!(looks_up(&mut room, &ear, visit, 1));
    }
}

#[test]
fn equipment_is_for_one_at_a_time() {
    let mut thing = thing("gym_equipment", "0", has_effect(30));
    Arc::make_mut(&mut thing.item.definition).length = 2;
    let (mut room, _) = with(Gear::default(), thing);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    walk(&mut room, &ear, one, at(3, 1), 6);
    let (other, ear) = enter(&mut room, 2, Rights::None);
    assert_eq!(walk(&mut room, &ear, other, at(3, 2), 8), [""; 0]);
}

#[test]
fn equipment_that_is_moved_away_leaves_nobody_working_out() {
    let (mut room, _) = with(Gear::default(), thing("gym_equipment", "0", has_effect(30)));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    walk(&mut room, &ear, visit, at(3, 1), 6);
    room.apply(Command::PickUp(visit, THING));
    assert!(pass(&mut room, &ear, 0).contains(&"0 wears 0".to_owned()));
    assert!(looks_up(&mut room, &ear, visit, 3));
}

#[test]
fn a_tile_gives_its_effect_and_takes_it_away_and_keeps_to_ranks() {
    let gear = Gear {
        reserved: [(5, 4)].into(),
        ..Gear::default()
    };
    let (mut room, _) = with(gear, thing("tile_fxprovider_nfs", "effectId=5;", |_| {}));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    assert_eq!(walk(&mut room, &ear, visit, at(3, 1), 6), [""; 0]);
    walk(&mut room, &ear, visit, at(1, 1), 6);

    let keys = Keys {
        rank: 4,
        ..Keys::default()
    };
    room.apply(Command::HandKeys(visit, keys, Vec::new()));
    let worn = |heard: Vec<String>| -> Vec<String> {
        heard.into_iter().filter(|w| w.contains("wears")).collect()
    };
    let heard = walk(&mut room, &ear, visit, at(3, 1), 6);
    assert_eq!(worn(heard), ["0 wears 5"]);
    walk(&mut room, &ear, visit, at(1, 1), 6);
    let heard = walk(&mut room, &ear, visit, at(3, 1), 6);
    assert_eq!(worn(heard), ["0 wears 0"]);
}

#[test]
fn a_way_out_is_for_those_whose_walk_ends_there() {
    let (mut room, pages) = with(
        Gear::default(),
        thing("step_link", "internalLink=9;", |_| {}),
    );
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    let ways = |pages: &Pages| {
        let entries = pages.take_all().into_iter();
        let ways = entries.filter_map(|entry| match entry {
            Entry::WayOut(_, room) => Some(room),
            _ => None,
        });
        ways.collect::<Vec<i32>>()
    };
    walk(&mut room, &ear, visit, at(4, 1), 12);
    assert_eq!(ways(&pages), [0_i32; 0]);
    walk(&mut room, &ear, visit, at(3, 1), 12);
    assert_eq!(ways(&pages), [9]);
}
