//! Furniture with a trick of its own.

use std::sync::Arc;

use polaris_game::furniture::{FloorItem, ItemId};
use polaris_game::{
    Arrangement, Command, Direction, Endowment, Entry, Item, Order, Placement, Position, Rights,
    Room, Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, tick};

const THING: ItemId = ItemId::new(5);

fn thing(kind: &str, state: &str, change: impl FnOnce(&mut Item)) -> FloorItem {
    let mut item = item(kind, THING, state);
    change(&mut item);
    FloorItem {
        item,
        position: at(3, 1),
        rotation: Direction::East,
        z: 0.0,
    }
}

fn with(things: Vec<FloorItem>) -> (Room<Ear>, Pages) {
    furnished(Settings::default(), Arrangement::new(things, [], false))
}

fn rocket(item: &mut Item) {
    let definition = Arc::make_mut(&mut item.definition);
    definition.states = 3;
    definition.service.burns_for = 1000;
}

/// What is heard of the thing's state in so many cycles.
fn shown(room: &mut Room<Ear>, ear: &Ear, cycles: u32) -> Vec<String> {
    let mut heard = ear.take();
    for _ in 0..cycles {
        tick(room);
        heard.extend(ear.take());
    }
    let is_of_it = |what: &String| what.contains("item 5") || what.contains("picked up 5");
    heard.into_iter().filter(is_of_it).collect()
}

fn leap(room: &mut Room<Ear>, visit: VisitId, to: Position) {
    room.apply(Command::Order(visit, Order::Leap(true)));
    room.apply(Command::Walk(visit, to));
    room.apply(Command::Order(visit, Order::Leap(false)));
}

/// Effects people were to have.
fn endowed(pages: &Pages) -> Vec<Endowment> {
    let entries = pages.take_all().into_iter();
    let effects = entries.filter_map(|entry| match entry {
        Entry::Endowed(_, endowment) => Some(endowment),
        _ => None,
    });
    effects.collect()
}

#[test]
fn fireworks_are_loaded_where_they_are_put_and_again_after_they_have_gone_off() {
    let (mut room, _) = with(Vec::new());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    let rocket = thing("fireworks", "0", rocket).item;
    let place = Placement::Floor(at(3, 1), Direction::East);
    room.apply(Command::Place(visit, Box::new(rocket), place));
    ear.take();
    room.apply(Command::Use(visit, THING));
    // It cannot be set off again while it is going off.
    room.apply(Command::Use(visit, THING));
    assert_eq!(shown(&mut room, &ear, 4), ["item 5 is 2", "item 5 is 1"]);
}

#[test]
fn whoever_has_no_rights_walks_up_to_fireworks() {
    let (mut room, _) = with(vec![thing("fireworks", "1", rocket)]);
    let (visit, ear) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Use(visit, THING));
    assert_eq!(shown(&mut room, &ear, 0), [""; 0]);
    assert_eq!(shown(&mut room, &ear, 10).first().unwrap(), "item 5 is 2");
}

#[test]
fn a_pyramid_opens_and_shuts_unless_somebody_is_on_it() {
    let pyramid = |item: &mut Item| Arc::make_mut(&mut item.definition).allows_walking = true;
    let (mut room, _) = with(vec![thing("pyramid", "0", pyramid)]);
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    let turns = shown(&mut room, &ear, 200);
    assert!(turns.len() > 4, "{turns:?}");
    assert!(turns.iter().step_by(2).all(|turn| turn == "item 5 is 1"));
    assert!(
        turns
            .iter()
            .skip(1)
            .step_by(2)
            .all(|turn| turn == "item 5 is 0")
    );

    leap(&mut room, visit, at(3, 1));
    ear.take();
    assert_eq!(shown(&mut room, &ear, 200), [""; 0]);
}

#[test]
fn a_stone_is_hewn_at_by_its_owner_with_a_helmet_until_it_is_done() {
    let (mut room, pages) = with(vec![thing("viking_cotie", "3", |_| {})]);
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    room.apply(Command::Use(visit, THING));
    assert_eq!(shown(&mut room, &ear, 0), [""; 0]);
    room.apply(Command::Order(visit, Order::Wear(172)));
    pages.take_all();
    for _ in 0..4 {
        room.apply(Command::Use(visit, THING));
    }
    assert_eq!(shown(&mut room, &ear, 0), ["item 5: 4", "item 5: 5"]);
    assert_eq!(pages.take_all().len(), 0, "it is not written down");
    assert_eq!(pages.take_feats(), ["1 ViciousViking +1"]);
}

#[test]
fn a_whole_totem_has_an_effect_for_its_owner() {
    let above = |kind: &str, id: i32, state: &str, z: f64| {
        let mut piece = thing(kind, state, |_| {});
        piece.item.id = ItemId::new(id);
        FloorItem { z, ..piece }
    };
    let totem = vec![
        above("totem_leg", 6, "9", 0.0),
        above("totem_head", 7, "12", 1.0),
        above("totem_planet", 5, "1", 2.0),
    ];
    let (mut room, pages) = with(totem);
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Use(visit, THING));
    let endowment = Endowment {
        effect: 25,
        lasts: 86_400,
        from: None,
    };
    assert_eq!(endowed(&pages), [endowment]);
    ear.take();
    room.apply(Command::Endow(visit, endowment));
    assert_eq!(ear.take(), ["0 wears 25"]);
}

#[test]
fn a_box_with_an_effect_is_opened_once_by_its_owner_and_goes() {
    let boxed = |item: &mut Item| Arc::make_mut(&mut item.definition).service.effect_on_women = 7;
    let (mut room, pages) = with(vec![thing("fx_box", "0", boxed)]);
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    let (other, _) = enter(&mut room, 2, Rights::Owner);
    room.apply(Command::Use(other, THING));
    assert_eq!(endowed(&pages), []);
    room.apply(Command::Use(visit, THING));
    room.apply(Command::Use(visit, THING));
    let endowment = Endowment {
        effect: 7,
        lasts: 0,
        from: Some(THING),
    };
    assert_eq!(endowed(&pages), [endowment]);
    room.apply(Command::PickUp(visit, THING));
    ear.take();
    room.apply(Command::Endow(visit, endowment));
    assert_eq!(pages.take_all(), [Entry::Discarded(THING)]);
    assert_eq!(shown(&mut room, &ear, 2), ["item 5 is 1", "picked up 5"]);

    // One that is there for a while only stays shut.
    let rented = |item: &mut Item| {
        boxed(item);
        item.rented_for = 60;
    };
    let (mut room, pages) = with(vec![thing("fx_box", "0", rented)]);
    let (visit, _) = enter(&mut room, 1, Rights::None);
    room.apply(Command::Use(visit, THING));
    assert_eq!(endowed(&pages), []);
}
