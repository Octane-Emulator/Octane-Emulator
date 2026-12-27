//! Boxes that people push about, and cannons that blow people out of the room.

use polaris_game::furniture::{FloorItem, ItemId};
use polaris_game::{Arrangement, Command, Direction, Position, Rights, Room, Settings, VisitId};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::stage::{Ear, Pages, arrival, at, furnished, tick};

const THING: ItemId = ItemId::new(5);

fn with(kind: &str, rotation: Direction) -> (Room<Ear>, Pages) {
    let thing = FloorItem {
        item: item(kind, THING, "0"),
        position: at(2, 1),
        rotation,
        z: 0.0,
    };
    furnished(Settings::default(), Arrangement::new([thing], [], false))
}

fn walk(room: &mut Room<Ear>, visit: VisitId, to: Position) {
    room.apply(Command::Walk(visit, to));
    pass(room, 6);
}

fn pass(room: &mut Room<Ear>, cycles: u32) {
    for _ in 0..cycles {
        tick(room);
    }
}

/// What somebody has heard of the thing in the room, and of those who are gone.
fn about(ear: &Ear) -> Vec<String> {
    let mut heard = ear.take();
    heard.retain(|what| {
        ["item 5", "moved 5", "5 rolls", "removed"]
            .iter()
            .any(|start| what.starts_with(start))
    });
    heard
}

/// Has somebody use the thing, and gives where they last were as they then went somewhere.
fn push(room: &mut Room<Ear>, ear: &Ear, visit: VisitId) -> (Vec<String>, Option<String>) {
    ear.take();
    room.apply(Command::Use(visit, THING));
    let rolled = about(ear);
    pass(room, 5);
    let last = ear.take().into_iter().rfind(|what| what.contains(" at "));
    let last = last.and_then(|what| what.split_once(" facing").map(|(at, _)| at.to_owned()));
    (rolled, last)
}

#[test]
fn somebody_pushes_a_box_and_walks_after_it() {
    let (mut room, _) = with("puzzle_box", Direction::North);
    let (visit, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, visit, at(0, 0));
    // Whoever is not beside it only walks up to it.
    let (rolled, last) = push(&mut room, &ear, visit);
    assert_eq!(rolled, [""; 0]);
    assert_eq!(last.as_deref(), Some("0 at 1,1"));

    for x in [2, 3] {
        let (rolled, last) = push(&mut room, &ear, visit);
        let slides = format!("5 rolls from {x},1 at 0.0 to {},1 at 0.0", x + 1);
        assert_eq!(rolled, ["moved 5".to_owned(), slides]);
        assert_eq!(last, Some(format!("0 at {x},1")));
    }
    // There is no floor behind it any more.
    assert_eq!(push(&mut room, &ear, visit), (Vec::new(), None));
}

#[test]
fn a_box_is_not_pushed_onto_anybody() {
    let (mut room, _) = with("puzzle_box", Direction::North);
    let (other, _) = enter(&mut room, 1, Rights::None);
    walk(&mut room, other, at(3, 1));
    let (visit, ear) = enter(&mut room, 2, Rights::None);
    walk(&mut room, visit, at(1, 1));
    assert_eq!(push(&mut room, &ear, visit), (Vec::new(), None));
}

#[test]
fn a_cannon_blows_whoever_is_in_front_of_it_out_of_the_room() {
    let (mut room, _) = with("cannon", Direction::North);
    let (gunner, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, gunner, at(4, 1));
    let (owner, _) = enter(&mut room, 2, Rights::Owner);
    walk(&mut room, owner, at(1, 1));
    let (_, hit) = enter(&mut room, 3, Rights::None);
    about(&ear);
    hit.take();

    room.apply(Command::Use(gunner, THING));
    assert_eq!(about(&ear), ["item 5 is 1"]);
    // It has to cool down first, and whoever has lit it stays where they are.
    room.apply(Command::Use(gunner, THING));
    room.apply(Command::Walk(gunner, at(4, 2)));
    pass(&mut room, 1);
    assert_eq!(about(&ear), [""; 0]);
    pass(&mut room, 1);
    assert_eq!(about(&ear), ["removed 2"]);
    let last = hit.take();
    assert_eq!(last[last.len() - 2..], ["a cannonball", "left: Blown"]);

    pass(&mut room, 3);
    walk(&mut room, gunner, at(4, 2));
    about(&ear);
    room.apply(Command::Use(gunner, THING));
    assert_eq!(about(&ear), ["item 5 is 0"]);
}

#[test]
fn a_cannon_spares_whom_nobody_may_send_away_and_harms_nobody_once_it_is_gone() {
    let (mut room, _) = with("cannon", Direction::North);
    let (gunner, ear) = enter(&mut room, 1, Rights::Owner);
    walk(&mut room, gunner, at(4, 1));
    let mut staff = arrival(2, 2, &Ear::default());
    staff.wired.is_unkickable = true;
    room.apply(Command::Enter(Box::new(staff)));
    about(&ear);
    room.apply(Command::Use(gunner, THING));
    pass(&mut room, 5);
    assert_eq!(about(&ear), ["item 5 is 1"]);

    walk(&mut room, VisitId::new(2), at(0, 2));
    let (_, target) = enter(&mut room, 3, Rights::None);
    room.apply(Command::Use(gunner, THING));
    room.apply(Command::PickUp(gunner, THING));
    ear.take();
    target.take();
    pass(&mut room, 3);
    walk(&mut room, gunner, at(4, 2));
    assert!(!target.take().contains(&"a cannonball".to_owned()));
    // Whoever has lit it is free to go all the same.
    assert!(ear.take().iter().any(|what| what.contains("0 at 4,2")));
}

#[test]
fn a_cannon_is_lit_at_its_fuse() {
    let (mut room, _) = with("cannon", Direction::North);
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    // In front of it, beside its barrel, and beside the fuse.
    for (to, is_lit) in [(at(1, 1), false), (at(2, 0), false), (at(3, 0), true)] {
        walk(&mut room, visit, to);
        about(&ear);
        room.apply(Command::Use(visit, THING));
        assert_eq!(about(&ear).contains(&"item 5 is 1".to_owned()), is_lit);
    }
}
