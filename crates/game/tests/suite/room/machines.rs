//! Furniture at work: what comes of using it or stepping on it, as the clients of the people there see it.

use std::sync::Arc;

use polaris_game::furniture::{FloorItem, Kind, Mount, Owner, Service, Shuffle};
use polaris_game::{
    Arrangement, Command, Definition, Direction, Entry, Goal, Handling, Item, ItemId, Objection,
    Position, Rights, Room, Settings, VisitId, WiredPass,
};
use polaris_runtime::Room as _;

use super::stage::{Ear, Pages, at, enter, furnished, settle, tick};

const THING: ItemId = ItemId::new(1);
/// Where the thing stands that a test is about.
const PLACE: Position = Position::new(3, 1);

fn thing(kind: &str, states: i32, service: Service) -> FloorItem {
    FloorItem {
        item: Item {
            id: THING,
            definition: Arc::new(Definition {
                id: 1,
                title: String::new(),
                sprite: 1,
                name: "thing".to_owned(),
                mount: Mount::Floor,
                width: 1,
                length: 1,
                height: 0.1,
                heights: Vec::new(),
                allows_stacking: true,
                allows_walking: false,
                allows_sitting: false,
                allows_lying: false,
                is_invisible: false,
                states,
                kind: Kind::named(kind),
                service,
                drawing: polaris_game::furniture::Drawing::default(),
            }),
            owner: Owner {
                id: 9,
                name: "user 9".into(),
            },
            borrower: None,
            state: "0".to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: polaris_game::furniture::Stage::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        position: PLACE,
        rotation: Direction::West,
        z: 0.0,
    }
}

fn hands_out(what: i32) -> Service {
    Service {
        hands_out: vec![what],
        ..Service::default()
    }
}

fn has_effect(on_women: i32) -> Service {
    Service {
        effect_on_women: on_women,
        ..Service::default()
    }
}

/// A room with one thing in it, and somebody who has come in and heard all about it.
fn room_with(things: impl IntoIterator<Item = FloorItem>) -> (Room<Ear>, Pages, VisitId, Ear) {
    let settings = Settings {
        idling: None,
        ..Settings::default()
    };
    let (mut room, pages) = furnished(settings, Arrangement::new(things, [], false));
    let (visit, ear) = enter(&mut room, 1);
    (room, pages, visit, ear)
}

/// What somebody hears of the thing and themselves in some cycles, one line for each.
fn hear(room: &mut Room<Ear>, ear: &Ear, cycles: usize) -> Vec<String> {
    let is_told = |line: &String| !line.contains("facing") && line != "heights have changed";
    (0..cycles)
        .map(|_| {
            tick(room);
            ear.take()
                .into_iter()
                .filter(is_told)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .collect()
}

fn walk_to(room: &mut Room<Ear>, visit: VisitId, ear: &Ear, to: Position) {
    settle(room, visit, to);
    ear.take();
}

fn give_rights(room: &mut Room<Ear>, visit: VisitId, ear: &Ear) {
    room.apply(Command::Entitle(visit, Rights::Given, WiredPass::default()));
    ear.take();
}

fn saved(pages: &Pages) -> Vec<String> {
    let entries = pages.take_all().into_iter();
    let states = entries.map(|entry| match entry {
        Entry::Changed(record) => record.state,
        other => panic!("nothing else happens here: {other:?}"),
    });
    states.collect()
}

#[test]
fn a_dice_rolls_for_whoever_is_beside_it_and_is_saved_with_what_it_shows() {
    let (mut room, pages, visit, ear) = room_with([thing("dice", 6, Service::default())]);
    room.apply(Command::Handle(visit, THING, Handling::Roll));
    assert!(ear.take().is_empty(), "it is out of reach");

    walk_to(&mut room, visit, &ear, at(2, 0));
    for _ in 0..2 {
        room.apply(Command::Handle(visit, THING, Handling::Roll));
    }
    assert_eq!(ear.take(), ["item 1 is -1", "heights have changed"], "once");
    room.apply(Command::Handle(visit, THING, Handling::PutBack));
    assert!(ear.take().is_empty(), "it is still rolling");
    assert_eq!(hear(&mut room, &ear, 4), ["", "", "item 1: 6", ""]);
    let shows: i32 = saved(&pages).concat().parse().unwrap();
    assert!((1..=6).contains(&shows));

    room.apply(Command::Handle(visit, THING, Handling::PutBack));
    assert_eq!(saved(&pages), ["0"]);
}

#[test]
fn whoever_puts_back_what_is_no_dice_is_found_out() {
    let (mut room, pages, visit, _) = room_with([thing("vendingmachine", 2, Service::default())]);
    room.apply(Command::Handle(visit, THING, Handling::PutBack));
    let entries = pages.take_all();
    let [Entry::Objected(who, Objection::IsNoDice(item, _))] = entries.as_slice() else {
        panic!("it is said to the hotel: {entries:?}");
    };
    assert_eq!((*who, *item), (visit, THING));
}

#[test]
fn nobody_rolls_dice_while_the_room_forbids_it() {
    let mut switch = thing("conf_dice_disable", 2, Service::default());
    switch.item.id = ItemId::new(2);
    switch.position = at(0, 0);
    switch.item.state = "1".to_owned();
    let dice = thing("dice", 6, Service::default());
    let (mut room, _, visit, ear) = room_with([dice, switch]);
    walk_to(&mut room, visit, &ear, at(2, 1));
    for handling in [Handling::Roll, Handling::PutBack] {
        room.apply(Command::Handle(visit, THING, handling));
    }
    assert_eq!(ear.take(), [""; 0]);
}

#[test]
fn a_dice_that_is_picked_up_does_not_go_on_rolling() {
    let (mut room, pages, visit, ear) = room_with([thing("dice", 6, Service::default())]);
    walk_to(&mut room, visit, &ear, at(2, 1));
    room.apply(Command::Handle(visit, THING, Handling::Roll));
    room.apply(Command::Entitle(visit, Rights::Owner, WiredPass::default()));
    room.apply(Command::PickUp(visit, THING));
    ear.take();
    assert_eq!(hear(&mut room, &ear, 4), ["", "", "", ""]);
    let entries = pages.take_all();
    let [Entry::PickedUp(_, item)] = entries.as_slice() else {
        panic!("it is only picked up");
    };
    assert_eq!(item.state, "0");
}

#[test]
fn chance_puts_things_in_a_state_that_is_not_saved() {
    let shuffled = Service {
        shuffle: Some(Shuffle {
            states: 1,
            takes: 700,
        }),
        ..Service::default()
    };
    let (mut room, pages, visit, ear) = room_with([thing("random_state", 3, shuffled)]);
    for _ in 0..2 {
        room.apply(Command::Handle(visit, THING, Handling::Shuffle));
    }
    assert_eq!(ear.take(), ["item 1 is 0", "heights have changed"], "once");
    assert_eq!(hear(&mut room, &ear, 3), ["", "item 1 is 1", ""]);
    assert_eq!(saved(&pages), [""; 0]);
}

#[test]
fn a_machine_is_walked_up_to_and_hands_something_out() {
    let (mut room, pages, visit, ear) = room_with([thing("vendingmachine", 2, hands_out(7))]);
    room.apply(Command::Use(visit, THING));
    let heard = hear(&mut room, &ear, 7);
    assert_eq!(
        heard,
        ["", "", "item 1: 1", "", "", "0 holds 7, moved 1", ""]
    );
    assert!(saved(&pages).is_empty(), "it was only busy");
    assert_eq!(pages.take_goals(), [(1, Goal::VisitRoom)], "it is no find");
}

#[test]
fn a_machine_is_used_from_the_front_unless_it_has_no_sides() {
    for (kind, is_used) in [("vendingmachine", false), ("vendingmachine_no_sides", true)] {
        let (mut room, _, visit, ear) = room_with([thing(kind, 2, hands_out(7))]);
        walk_to(&mut room, visit, &ear, at(3, 0));
        room.apply(Command::Use(visit, THING));
        assert_eq!(!ear.take().is_empty(), is_used, "{kind}");
    }
}

#[test]
fn an_effect_from_a_machine_wears_off() {
    let machine = thing("effect_vendingmachine_no_sides", 2, hands_out(4));
    let (mut room, _, visit, ear) = room_with([machine]);
    walk_to(&mut room, visit, &ear, at(2, 1));
    room.apply(Command::Use(visit, THING));
    ear.take();
    assert_eq!(hear(&mut room, &ear, 3).concat(), "0 wears 4, moved 1");
    assert_eq!(hear(&mut room, &ear, 60).concat(), "");
    assert_eq!(hear(&mut room, &ear, 1).concat(), "0 wears 0");
}

#[test]
fn what_hands_things_out_is_busy_for_a_moment() {
    let (mut room, pages, visit, ear) = room_with([thing("handitem", 2, hands_out(7))]);
    room.apply(Command::Use(visit, THING));
    assert!(ear.take().is_empty(), "it is out of reach");
    walk_to(&mut room, visit, &ear, at(2, 1));
    for _ in 0..2 {
        room.apply(Command::Use(visit, THING));
    }
    let heard = ear.take();
    assert_eq!(heard, ["0 holds 7", "item 1: 1", "heights have changed"]);
    assert_eq!(hear(&mut room, &ear, 2), ["moved 1", ""]);
    assert!(pages.take_goals().contains(&(1, Goal::GrabHandItem)));
}

#[test]
fn a_switch_is_walked_up_to_and_pressed_by_anybody() {
    let (mut room, pages, visit, ear) = room_with([thing("switch", 2, Service::default())]);
    room.apply(Command::Use(visit, THING));
    let heard = hear(&mut room, &ear, 4);
    assert_eq!(heard, ["", "", "item 1 is 1", ""]);
    room.apply(Command::Use(visit, THING));
    assert_eq!(saved(&pages), ["1", "0"]);
}

#[test]
fn a_switch_pressed_from_afar_goes_on_twice_for_whoever_has_rights() {
    let switch = thing("switch_remote_control", 5, Service::default());
    let (mut room, pages, visit, ear) = room_with([switch]);
    room.apply(Command::Use(visit, THING));
    assert_eq!(saved(&pages), ["1"]);
    give_rights(&mut room, visit, &ear);
    room.apply(Command::Use(visit, THING));
    assert_eq!(saved(&pages), ["2", "3"]);
}

#[test]
fn some_furniture_only_works_for_those_in_costume() {
    let (mut room, pages, visit, ear) = room_with([thing("effect_toggle", 3, has_effect(12))]);
    give_rights(&mut room, visit, &ear);
    room.apply(Command::Use(visit, THING));
    assert_eq!(saved(&pages), [""; 0]);
    room.apply(Command::Order(visit, polaris_game::Order::Wear(12)));
    for _ in 0..4 {
        room.apply(Command::Use(visit, THING));
    }
    assert_eq!(
        saved(&pages),
        ["1", "2"],
        "and goes no further than its last"
    );
}

#[test]
fn a_plate_is_down_while_somebody_is_on_it() {
    let (mut room, pages, visit, ear) = room_with([thing("pressureplate", 2, Service::default())]);
    walk_to(&mut room, visit, &ear, at(2, 1));
    room.apply(Command::Walk(visit, PLACE));
    assert_eq!(hear(&mut room, &ear, 2), ["item 1 is 1", ""]);

    // Somebody who takes their place and leaves the hotel from there lets it up as well.
    room.apply(Command::Walk(visit, at(4, 1)));
    assert_eq!(hear(&mut room, &ear, 1), ["item 1 is 0"]);
    let (other, _) = enter(&mut room, 2);
    walk_to(&mut room, other, &ear, PLACE);
    room.apply(Command::Leave(other));
    let heard = ear.take();
    assert!(heard.contains(&"item 1 is 0".to_owned()), "{heard:?}");
    assert_eq!(saved(&pages), [""; 0]);
}

#[test]
fn a_plate_for_a_group_takes_somebody_on_every_square() {
    let mut plate = thing("pressureplate_group", 2, Service::default());
    Arc::make_mut(&mut plate.item.definition).length = 2;
    let (mut room, _, visit, ear) = room_with([plate]);
    walk_to(&mut room, visit, &ear, at(4, 1));
    let (other, _) = enter(&mut room, 2);
    ear.take();
    room.apply(Command::Walk(other, PLACE));
    assert_eq!(hear(&mut room, &ear, 4).concat(), "item 1 is 1");
}

#[test]
fn a_colour_plate_counts_who_is_on_it() {
    let mut plate = thing("colorplate", 1, Service::default());
    Arc::make_mut(&mut plate.item.definition).allows_walking = true;
    let (mut room, pages, visit, ear) = room_with([plate]);
    walk_to(&mut room, visit, &ear, PLACE);
    walk_to(&mut room, visit, &ear, at(4, 1));
    assert_eq!(saved(&pages), ["1", "0"]);
}

#[test]
fn a_pool_has_people_swim_until_they_are_out_of_it() {
    let mut pool = thing("default", 1, has_effect(29));
    Arc::make_mut(&mut pool.item.definition).allows_walking = true;
    let mut more = pool.clone();
    more.item.id = ItemId::new(2);
    more.position = at(4, 1);
    let (mut room, pages, visit, ear) = room_with([pool, more]);
    walk_to(&mut room, visit, &ear, at(2, 1));
    pages.take_goals();
    room.apply(Command::Walk(visit, PLACE));
    assert_eq!(hear(&mut room, &ear, 2), ["0 wears 29", ""]);
    room.apply(Command::Walk(visit, at(4, 1)));
    assert_eq!(hear(&mut room, &ear, 2), ["0 wears 0, 0 wears 29", ""]);
    room.apply(Command::Walk(visit, at(4, 0)));
    assert_eq!(hear(&mut room, &ear, 2), ["0 wears 0", ""]);
    assert_eq!(pages.take_goals(), [(1, Goal::Swim); 2]);

    walk_to(&mut room, visit, &ear, PLACE);
    room.apply(Command::Entitle(visit, Rights::Owner, WiredPass::default()));
    room.apply(Command::PickUp(visit, THING));
    let heard = ear.take();
    assert!(heard.contains(&"0 wears 0".to_owned()), "{heard:?}");
}

#[test]
fn an_effect_tile_leaves_people_with_its_effect() {
    let (mut room, _, visit, ear) = room_with([thing("effect_tile", 2, has_effect(5))]);
    walk_to(&mut room, visit, &ear, at(2, 1));
    room.apply(Command::Walk(visit, PLACE));
    let heard = hear(&mut room, &ear, 1);
    assert_eq!(heard, ["0 wears 5, 0 wears 5, item 1 is 1"]);
    room.apply(Command::Walk(visit, at(4, 1)));
    assert_eq!(hear(&mut room, &ear, 1), ["item 1 is 0"]);
}

#[test]
fn a_tile_that_hands_things_out_wants_people_to_stay() {
    let mut tile = thing("handitem_tile", 1, hands_out(7));
    Arc::make_mut(&mut tile.item.definition).allows_walking = true;
    let (mut room, _, visit, ear) = room_with([tile]);
    walk_to(&mut room, visit, &ear, at(2, 1));
    room.apply(Command::Walk(visit, PLACE));
    assert_eq!(hear(&mut room, &ear, 8).concat(), "0 holds 7");
    room.apply(Command::Walk(visit, at(4, 1)));
    hear(&mut room, &ear, 30);
    room.apply(Command::Walk(visit, PLACE));
    hear(&mut room, &ear, 2);
    room.apply(Command::Walk(visit, at(4, 1)));
    assert_eq!(hear(&mut room, &ear, 8).concat(), "", "they are gone");
}

#[test]
fn a_gate_lets_people_through_one_way() {
    let (mut room, _, visit, ear) = room_with([thing("onewaygate", 2, Service::default())]);
    let is_at = |room: &mut Room<Ear>, x: u16| {
        let (_, other) = enter(room, 5);
        room.apply(Command::Look(visit, at(0, 0)));
        tick(room);
        let heard = other.take().concat();
        room.apply(Command::Leave(VisitId::new(5)));
        heard.contains(&format!("0 at {x},1"))
    };
    room.apply(Command::Handle(visit, THING, Handling::PassThrough));
    assert!(ear.take().is_empty(), "they are not before it");
    room.apply(Command::Walk(visit, PLACE));
    assert_eq!(hear(&mut room, &ear, 4).concat(), "");

    walk_to(&mut room, visit, &ear, at(2, 1));
    room.apply(Command::Handle(visit, THING, Handling::PassThrough));
    assert_eq!(ear.take(), ["gate 1 opens"]);
    assert_eq!(hear(&mut room, &ear, 5).concat(), "gate 1 shuts");
    assert!(is_at(&mut room, 4), "they are on the other side");
    ear.take();
    room.apply(Command::Handle(visit, THING, Handling::PassThrough));
    assert!(ear.take().is_empty(), "there is no way back");
}

#[test]
fn a_gate_with_no_way_out_stays_shut() {
    let wall = |name| {
        let mut wall = thing(name, 1, Service::default());
        wall.item.id = ItemId::new(2);
        wall.position = at(4, 1);
        wall
    };
    let gate = || thing("onewaygate", 2, Service::default());
    let (mut room, _, visit, ear) = room_with([gate(), wall("dice")]);
    walk_to(&mut room, visit, &ear, at(2, 1));
    room.apply(Command::Handle(visit, THING, Handling::PassThrough));
    assert_eq!(hear(&mut room, &ear, 4).concat(), "");

    // Nor is there one where somebody stands.
    let (mut room, _, visit, ear) = room_with([gate()]);
    let (other, _) = enter(&mut room, 5);
    let (_, _) = enter(&mut room, 6);
    room.apply(Command::Handle(other, THING, Handling::PassThrough));
    walk_to(&mut room, visit, &ear, at(2, 1));
    room.apply(Command::Handle(visit, THING, Handling::PassThrough));
    hear(&mut room, &ear, 6);
    walk_to(&mut room, other, &ear, at(2, 1));
    room.apply(Command::Handle(other, THING, Handling::PassThrough));
    assert_eq!(hear(&mut room, &ear, 4).concat(), "", "the first is there");
}

/// The figures somebody has had put on by the room, and whether each is theirs to keep.
fn put_on(pages: &Pages) -> Vec<(String, bool)> {
    let entries = pages.take_all().into_iter();
    let figures = entries.filter_map(|entry| match entry {
        Entry::Kitted(_, outfit) => Some((outfit.figure, outfit.is_own)),
        _ => None,
    });
    figures.collect()
}

#[test]
fn whoever_walks_right_up_to_some_furniture_has_clothes_from_it() {
    let clothes = Service {
        clothes: "hd-99-1.ca-7-62".to_owned(),
        ..Service::default()
    };
    let mut towel = thing("default", 1, clothes);
    Arc::make_mut(&mut towel.item.definition).allows_walking = true;
    let (mut room, pages, visit, ear) = room_with([towel]);
    walk_to(&mut room, visit, &ear, at(2, 1));

    walk_to(&mut room, visit, &ear, at(4, 1));
    assert_eq!(put_on(&pages), [], "they only walk over it");
    walk_to(&mut room, visit, &ear, at(4, 2));
    walk_to(&mut room, visit, &ear, PLACE);
    let worn = put_on(&pages);
    let [(figure, true)] = worn.as_slice() else {
        panic!("they have it on once: {worn:?}");
    };
    assert!(figure.ends_with(".hd-99-1.ca-7-62"), "{figure}");
    assert_eq!(figure.matches("hd-").count(), 1, "{figure}");

    walk_to(&mut room, visit, &ear, at(2, 1));
    walk_to(&mut room, visit, &ear, PLACE);
    assert_eq!(put_on(&pages), [], "they have only stepped back onto it");
}

#[test]
fn nothing_comes_of_somebody_who_walks_over_a_toy_for_pets() {
    for (kind, feels_it) in [("pet_toy", false), ("fireworks", false), ("default", true)] {
        let mut toy = thing(kind, 1, has_effect(12));
        Arc::make_mut(&mut toy.item.definition).allows_walking = true;
        let (mut room, _, visit, ear) = room_with([toy]);
        room.apply(Command::Walk(visit, PLACE));
        let heard = (0..6).flat_map(|_| {
            tick(&mut room);
            ear.take()
        });
        let heard: Vec<String> = heard.collect();
        let has_effect = heard.iter().any(|line| line.contains("wears"));
        assert_eq!(has_effect, feels_it, "{kind}: {heard:?}");
    }
}
