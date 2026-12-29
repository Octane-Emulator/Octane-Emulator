//! People who are out of sight, look like an animal, or are led by somebody else.

use polaris_game::{Command, Entry, Gesture, Goal, ItemId, Order, Room, Settings, Shape};
use polaris_runtime::Room as _;

use super::stage::{Ear, arrival, at, enter, room, room_with_ledger, settle, tick};

/// What somebody hears who comes in.
fn come_in(room: &mut Room<Ear>, user: i32) -> Vec<String> {
    let ear = Ear::default();
    let visit = u64::try_from(user).unwrap();
    room.apply(Command::Enter(Box::new(arrival(user, visit, &ear))));
    ear.take()
}

#[test]
fn nobody_sees_somebody_who_is_out_of_sight() {
    let mut room = room();
    let (one, _) = enter(&mut room, 1);
    let (_, other) = enter(&mut room, 2);
    settle(&mut room, one, at(3, 1));
    other.take();

    room.apply(Command::Vanish(one, true));
    let gone = other.take();
    assert_eq!(gone, ["removed 0"]);
    let seen = come_in(&mut room, 3);
    assert!(seen.contains(&"users: 2".to_owned()), "{seen:?}");
    assert!(!seen.join("; ").contains("0 at 3,1"), "{seen:?}");

    other.take();
    room.apply(Command::Vanish(one, false));
    let back = other.take().join("; ");
    assert!(
        back.contains("0 at 0,1"),
        "they come in by the door: {back}"
    );
}

#[test]
fn whoever_looks_like_an_animal_does_so_to_those_who_come_later() {
    let mut room = room();
    let (one, ear) = enter(&mut room, 1);
    ear.take();
    let shape = Shape {
        species: 3,
        breed: 2,
        colour: "00FF00".to_owned(),
    };
    room.apply(Command::TakeShape(one, shape));
    assert_eq!(ear.take(), ["removed 0", "pets: 1, first 1: user 1"]);

    let heard = come_in(&mut room, 2);
    let shown = heard.iter().skip_while(|told| *told != "removed 0").nth(1);
    assert!(
        shown.is_some_and(|told| told.starts_with("pets: 1")),
        "{heard:?}"
    );
}

#[test]
fn whoever_is_led_goes_and_dances_for_the_other() {
    let (mut room, pages) = room_with_ledger(Settings::default());
    let (one, ear) = enter(&mut room, 1);
    let (two, _) = enter(&mut room, 2);
    settle(&mut room, two, at(3, 1));
    pages.take_goals();
    ear.take();

    room.apply(Command::LeadOn(one, Some(two)));
    room.apply(Command::Walk(one, at(4, 1)));
    tick(&mut room);
    assert_eq!(ear.take(), ["1 at 3,1 facing 2 /mv 4,1,0.0/"]);
    room.apply(Command::Gesture(one, Gesture::Dance(2)));
    room.apply(Command::Gesture(one, Gesture::Act(1)));
    assert_eq!(pages.take_goals(), [], "nobody gets on by it");

    room.apply(Command::Leave(two));
    room.apply(Command::Gesture(one, Gesture::Dance(2)));
    assert_eq!(
        pages.take_goals(),
        [(1, Goal::Dance)],
        "they are free again"
    );
}

#[test]
fn an_effect_that_lasts_for_seconds_is_over_after_them() {
    let mut room = room();
    let (one, ear) = enter(&mut room, 1);
    ear.take();
    room.apply(Command::Order(one, Order::WearFor(140, 2)));
    assert_eq!(ear.take().len(), 1);
    for _ in 0..3 {
        tick(&mut room);
    }
    assert_eq!(ear.take(), [""; 0]);
    tick(&mut room);
    assert_eq!(ear.take().len(), 1, "it comes off");
}

#[test]
fn furniture_that_is_not_there_is_not_looked_into() {
    let (mut room, pages) = room_with_ledger(Settings::default());
    let (one, _) = enter(&mut room, 1);
    room.apply(Command::LookInto(one, ItemId::new(99), 1));
    let entries = pages.take_all();
    assert!(
        !entries
            .iter()
            .any(|entry| matches!(entry, Entry::LookedInto(_)))
    );
}

#[test]
fn whoever_loses_their_line_has_their_effect_again_when_they_are_back() {
    let mut room = room();
    let (one, ear) = enter(&mut room, 1);
    let (_, other) = enter(&mut room, 2);
    // It lasts for eight cycles, of which it is off for five.
    room.apply(Command::Order(one, Order::WearFor(140, 4)));
    room.apply(Command::Order(one, Order::LoseLine(170, 40)));
    for _ in 0..5 {
        tick(&mut room);
    }
    ear.take();
    other.take();
    room.apply(Command::Order(one, Order::FindLine(170)));
    room.apply(Command::Order(one, Order::FindLine(170)));
    assert_eq!(other.take().len(), 1, "it is on again, once");
    for _ in 0..2 {
        tick(&mut room);
    }
    assert_eq!(other.take(), [""; 0]);
    tick(&mut room);
    assert_eq!(other.take().len(), 1, "it comes off");

    room.apply(Command::Order(one, Order::LoseLine(170, 40)));
    room.apply(Command::Order(one, Order::Wear(5)));
    other.take();
    room.apply(Command::Order(one, Order::FindLine(170)));
    assert_eq!(
        other.take(),
        [""; 0],
        "what they have put on since stays on"
    );

    let new = Ear::default();
    ear.take();
    room.apply(Command::Reconnect(one, new.clone()));
    room.apply(Command::Order(one, Order::Wear(6)));
    assert_eq!((ear.take().len(), new.take().len()), (0, 1));
}
