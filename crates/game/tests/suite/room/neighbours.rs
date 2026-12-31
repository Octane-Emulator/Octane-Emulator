//! Water that runs together, what floats on it, and totems, partly held to what the emulator's own classes answered.

use std::sync::Arc;

use octane_game::furniture::{FloorItem, ItemId, next_head, set_on, totem_effect};
use octane_game::{
    Arrangement, Command, Direction, Entry, Layout, Placement, Position, Rights, Room, Settings,
};
use octane_runtime::{Room as _, RoomId};

use super::building::{enter, item};
use super::pets::pet;
use super::stage::{Ear, Pages, at, furnished, tick};

const NAMES: [&str; 4] = ["bw_water_1", "bw_water_2", "val13_water", "stackable_water"];

fn pool(id: i32, name: &str, position: Position, z: f64) -> FloorItem {
    let mut item = item("water", ItemId::new(id), "0");
    let definition = Arc::make_mut(&mut item.definition);
    let number = NAMES.iter().position(|&known| known == name).unwrap();
    definition.id = i32::try_from(number).unwrap();
    name.clone_into(&mut definition.name);
    (definition.width, definition.length) = (2, 2);
    definition.allows_walking = true;
    standing(item, position, z)
}

fn standing(item: octane_game::Item, position: Position, z: f64) -> FloorItem {
    FloorItem {
        item,
        position,
        rotation: Direction::North,
        z,
    }
}

fn piece(kind: &str, id: i32, state: &str, z: f64) -> FloorItem {
    standing(item(kind, ItemId::new(id), state), at(2, 1), z)
}

/// Every state that was written down, by what it is of.
fn states(pages: &Pages) -> Vec<(i32, String)> {
    let entries = pages.take_all().into_iter();
    let states = entries.filter_map(|entry| match entry {
        Entry::Changed(record) | Entry::Placed(_, record) => Some((record.id.get(), record.state)),
        _ => None,
    });
    states.collect()
}

fn edges(what: &str) -> String {
    let (map, pools) = what.split_once('|').unwrap();
    let pools: Vec<FloorItem> = pools
        .split('|')
        .zip(1..)
        .map(|(one, id)| {
            let [name, x, y, z] = one.split(':').collect::<Vec<_>>().try_into().unwrap();
            let position = Position::new(x.parse().unwrap(), y.parse().unwrap());
            pool(id, name, position, z.parse().unwrap())
        })
        .collect();
    let mut answers = vec!["0".to_owned(); pools.len()];
    let pages = Pages::default();
    let _room = Room::<Ear>::new(
        RoomId::new(1),
        Layout::parse(&map.replace('/', "\r\n"), 0, 0, 2).unwrap(),
        Settings::default(),
        Arrangement::new(pools, [], false),
        pages.clone(),
    );
    for (id, state) in states(&pages) {
        answers[usize::try_from(id).unwrap() - 1] = state;
    }
    answers.join(",")
}

fn answer(what: &str) -> String {
    let (subject, rest) = what.split_once(' ').unwrap();
    let parts: Vec<&str> = rest.split('|').collect();
    match (subject, parts.as_slice()) {
        ("water", _) => edges(rest),
        ("head", &[head, legs]) => set_on(head, Some(legs).filter(|&legs| legs != "none")),
        ("turn", &[head, legs]) => {
            set_on(&next_head(head), Some(legs).filter(|&legs| legs != "none"))
        }
        ("planet", &[planet, head, legs]) => {
            totem_effect(planet, head, legs).map_or("none".to_owned(), |effect| effect.to_string())
        }
        _ => panic!("{what}"),
    }
}

#[test]
fn water_and_totems_are_as_the_emulator_has_them() {
    let path = std::env::var("OCTANE_NEIGHBOURS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/neighbours.txt").into()
    });
    let golden = std::fs::read_to_string(path).unwrap();
    let mut compared = 0;
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, right) = line.split_once('\t').unwrap();
        assert_eq!(answer(what), right, "{what}");
        compared += 1;
    }
    assert!(compared > 2_500);
}

#[test]
fn water_runs_together_and_apart_again_as_it_comes_and_goes() {
    let first = pool(5, NAMES[0], at(1, 1), 0.0);
    let (mut room, pages) = furnished(Settings::default(), Arrangement::new([first], [], false));
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    let alone = states(&pages);
    room.apply(Command::Use(visit, ItemId::new(5)));
    assert_eq!(states(&pages), [], "nobody changes it by using it");
    let second = pool(6, NAMES[0], at(3, 1), 0.0).item;
    let place = Placement::Floor(at(3, 1), Direction::North);
    room.apply(Command::Place(visit, Box::new(second), place));
    let heard = ear.take();
    let anew = |what: &&String| what.starts_with("item 5: ") || what.starts_with("item 6: ");
    assert_eq!(heard.iter().filter(anew).count(), 2, "{heard:?}");
    let joined = states(&pages);
    assert!(joined.iter().any(|(id, _)| *id == 5), "{joined:?}");

    room.apply(Command::PickUp(visit, ItemId::new(6)));
    let apart = states(&pages);
    let last = |states: &[(i32, String)]| states.iter().rfind(|(id, _)| *id == 5).cloned();
    assert_eq!(last(&apart), last(&alone));
    assert_ne!(last(&joined), last(&alone));
}

#[test]
fn what_floats_does_so_where_there_is_water_everywhere_under_it() {
    let duck = standing(item("water_item", ItemId::new(7), "0"), at(1, 1), 0.5);
    let water = pool(5, NAMES[2], at(1, 1), 0.0);
    let (mut room, pages) = furnished(
        Settings::default(),
        Arrangement::new([water, duck], [], false),
    );
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    assert!(states(&pages).contains(&(7, "1".to_owned())));
    ear.take();
    room.apply(Command::Move(
        visit,
        ItemId::new(7),
        at(4, 1),
        Direction::North,
    ));
    assert!(ear.take().contains(&"moved 7".to_owned()));
    assert_eq!(states(&pages).last(), Some(&(7, "0".to_owned())));
}

#[test]
fn a_head_takes_the_colour_of_the_legs_and_loses_it_when_they_go() {
    let (legs, head) = (
        piece("totem_leg", 5, "1", 0.0),
        piece("totem_head", 6, "0", 1.0),
    );
    let (mut room, _) = furnished(
        Settings::default(),
        Arrangement::new([legs, head], [], false),
    );
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Use(visit, ItemId::new(6)));
    assert_eq!(ear.take(), ["item 6: 8", "heights have changed"]);
    room.apply(Command::Move(
        visit,
        ItemId::new(5),
        at(4, 1),
        Direction::North,
    ));
    assert!(ear.take().contains(&"item 6: 1".to_owned()));

    let (guest, _) = enter(&mut room, 2, Rights::None);
    ear.take();
    room.apply(Command::Use(guest, ItemId::new(6)));
    assert!(!ear.take().iter().any(|what| what.starts_with("item 6")));
}

#[test]
fn only_a_pet_that_can_swim_is_seen_to_swim() {
    for swims in [true, false] {
        let mut rex = pet(70, 1);
        Arc::make_mut(&mut rex.species).swims = swims;
        let water = pool(5, NAMES[0], at(2, 1), 0.0);
        let (mut room, _) = furnished(Settings::default(), Arrangement::new([water], [], false));
        let (visit, ear) = enter(&mut room, 1, Rights::Owner);
        let licence = octane_game::Licence::default();
        room.apply(Command::PlacePet(
            visit,
            Box::new(rex),
            Some(at(1, 1)),
            licence,
        ));
        let mut heard = Vec::new();
        for _ in 0..400 {
            tick(&mut room);
            heard.extend(ear.take());
        }
        assert_eq!(heard.iter().any(|what| what.contains("swm")), swims);
    }
}

#[test]
fn water_runs_together_anew_when_several_things_are_taken_at_once() {
    let mine = pool(5, NAMES[0], at(1, 1), 0.0);
    let mut theirs = pool(6, NAMES[0], at(3, 1), 0.0);
    let mut duck = standing(item("water_item", ItemId::new(7), "0"), at(3, 1), 0.5);
    (theirs.item.owner.id, duck.item.owner.id) = (2, 2);
    let apart = states(
        &furnished(
            Settings::default(),
            Arrangement::new([mine.clone()], [], false),
        )
        .1,
    );
    let (mut room, pages) = furnished(
        Settings::default(),
        Arrangement::new([mine, theirs, duck], [], false),
    );
    let (_, ear) = enter(&mut room, 1, Rights::Owner);
    assert_ne!(states(&pages).first(), apart.first());
    ear.take();

    room.apply(Command::ReturnTo(2));
    let heard = ear.take();
    assert!(
        heard.iter().any(|what| what.starts_with("item 5: ")),
        "{heard:?}"
    );
    let (mut water, mut back) = (Vec::new(), Vec::new());
    for entry in pages.take_all() {
        match entry {
            Entry::Changed(record) => water.push((record.id.get(), record.state)),
            Entry::Cleared(items) => back.extend(items),
            _ => {}
        }
    }
    assert_eq!(water.iter().rfind(|(id, _)| *id == 5), apart.first());
    let duck = back.iter().find(|item| item.id == ItemId::new(7));
    assert_eq!(duck.map(|duck| &*duck.state), Some("0"), "it is dry");
}
