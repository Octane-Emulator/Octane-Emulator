//! Hoppers, and going through them.

use std::sync::Arc;

use polaris_game::furniture::{Drawing, FloorItem, Kind, Mount, Owner, Service, Stage};
use polaris_game::room::Keys;
use polaris_game::{
    Arrangement, Command, Definition, Direction, Entry, Item, ItemId, Lead, Position, Room,
    Settings, VisitId,
};

use super::stage::{Ear, Pages, arrival, at, enter, furnished, tick};
use polaris_runtime::Room as _;

const ONE: ItemId = ItemId::new(11);
const OTHER: ItemId = ItemId::new(12);
const KIND: i32 = 7;

fn hopper(kind: &str, id: ItemId, position: Position, states: i32) -> FloorItem {
    FloorItem {
        item: Item {
            id,
            definition: Arc::new(Definition {
                id: KIND,
                title: String::new(),
                sprite: 1,
                name: kind.to_owned(),
                mount: Mount::Floor,
                width: 1,
                length: 1,
                height: 2.0,
                heights: Vec::new(),
                allows_stacking: false,
                allows_walking: false,
                allows_sitting: false,
                allows_lying: false,
                is_invisible: false,
                states,
                kind: Kind::named(kind),
                service: Service::default(),
                drawing: Drawing::default(),
            }),
            owner: Owner {
                id: 1,
                name: "user 1".into(),
            },
            borrower: None,
            state: "0".to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: Stage::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        position,
        z: 0.0,
        rotation: Direction::South,
    }
}

/// One at the top, two squares from the door, and another at the far end, both facing down.
fn two(kind: &str) -> (Room<Ear>, Pages) {
    let items = [
        hopper(kind, ONE, at(2, 0), 3),
        hopper(kind, OTHER, at(4, 0), 3),
    ];
    furnished(Settings::default(), Arrangement::new(items, [], false))
}

/// What somebody hears in so many cycles, each on a line.
fn cycles(room: &mut Room<Ear>, ear: &Ear, count: u32) -> Vec<String> {
    let heard = |_| {
        tick(room);
        let heard = ear.take().into_iter();
        let heard: Vec<_> = heard.filter(|l| l != "heights have changed").collect();
        heard.join(" | ")
    };
    (0..count).map(heard).collect()
}

fn use_it(room: &mut Room<Ear>, visit: VisitId) {
    room.apply(Command::Use(visit, ONE));
}

/// Somebody before the first hopper.
fn before_it(room: &mut Room<Ear>) -> (VisitId, Ear) {
    let (visit, ear) = enter(room, 1);
    room.apply(Command::Walk(visit, at(2, 1)));
    cycles(room, &ear, 6);
    (visit, ear)
}

/// Somebody who is in it, with the hotel asked where it leads.
fn in_it(room: &mut Room<Ear>, pages: &Pages) -> (VisitId, Ear) {
    let (visit, ear) = before_it(room);
    use_it(room, visit);
    pages.take_all();
    cycles(room, &ear, 4);
    assert!(
        matches!(pages.take_all()[..], [Entry::Hopped(who, item, KIND)] if who == visit && item == ONE)
    );
    (visit, ear)
}

#[test]
fn whoever_is_not_before_a_hopper_only_walks_there() {
    let (mut room, pages) = two("hopper");
    let (visit, ear) = enter(&mut room, 1);
    use_it(&mut room, visit);
    let heard = cycles(&mut room, &ear, 10);
    assert_eq!(heard[2], "0 at 2,1 facing 2 /");
    assert!(!heard.join(" ").contains("item"), "{heard:?}");
    assert!(
        !pages
            .take_all()
            .iter()
            .any(|e| matches!(e, Entry::Hopped(..)))
    );
}

#[test]
fn a_hopper_takes_people_to_another_in_the_room() {
    let (mut room, pages) = two("hopper");
    let (visit, ear) = before_it(&mut room);
    use_it(&mut room, visit);
    assert_eq!(ear.take(), ["item 11 is 1"]);
    assert_eq!(
        cycles(&mut room, &ear, 5),
        [
            // Where they are is told before they are seen to glide there.
            "0 at 2,0 facing 0 / | 0 at 2,1 facing 0 /mv 2,0,0.0/",
            "",
            "0 at 2,0 facing 0 /",
            "",
            "",
        ]
    );
    assert!(
        matches!(pages.take_all()[..], [Entry::Hopped(who, item, KIND)] if who == visit && item == ONE)
    );
    room.apply(Command::Lead(visit, Lead::Here(OTHER)));
    assert_eq!(ear.take(), ["item 11: 2", "heights have changed"]);
    assert_eq!(
        cycles(&mut room, &ear, 6),
        [
            "item 12: 2 | 0 at 4,0 facing 4 /",
            "item 11 is 0 | item 12: 1",
            "0 at 4,0 facing 4 /mv 4,1,0.0/",
            "0 at 4,1 facing 4 /",
            "item 12 is 0",
            "",
        ]
    );
}

#[test]
fn whom_a_hopper_takes_nowhere_steps_out_again() {
    let (mut room, pages) = two("hopper");
    let (visit, ear) = in_it(&mut room, &pages);
    room.apply(Command::Lead(visit, Lead::Nowhere));
    assert_eq!(ear.take(), ["moved 11", "heights have changed"]);
    let steps_out = [
        "item 11: 1",
        "0 at 2,0 facing 0 /mv 2,1,0.0/",
        "0 at 2,1 facing 4 /",
        "item 11 is 0",
    ];
    let heard = cycles(&mut room, &ear, 4);
    assert_eq!(heard[0], steps_out[0]);
    assert!(heard[1].contains("mv 2,1"), "{heard:?}");
    assert_eq!(heard[2..], steps_out[2..]);

    // It flashes first if there is one that is not for them.
    let (mut room, pages) = two("hopper");
    let (visit, ear) = in_it(&mut room, &pages);
    room.apply(Command::Lead(visit, Lead::Barred));
    assert_eq!(ear.take(), ["item 11: 2", "heights have changed"]);
    assert_eq!(cycles(&mut room, &ear, 2), ["moved 11", "item 11: 1"]);
}

#[test]
fn people_go_to_another_room_and_come_in_by_a_hopper() {
    let (mut room, pages) = two("hopper");
    let (visit, ear) = in_it(&mut room, &pages);
    room.apply(Command::Lead(visit, Lead::Away));
    ear.take();
    cycles(&mut room, &ear, 1);
    assert!(matches!(pages.take_all()[..], [Entry::Departed(who)] if who == visit));

    let (mut room, _) = two("hopper");
    let (_, onlooker) = enter(&mut room, 2);
    let mut arrival = arrival(1, 1, &Ear::default());
    arrival.by = Some(ONE);
    room.apply(Command::Enter(Box::new(arrival)));
    assert_eq!(
        onlooker.take(),
        [
            "users: 1",
            "1 at 2,0 facing 4 /",
            "item 11: 2",
            "heights have changed"
        ]
    );
    assert_eq!(
        cycles(&mut room, &onlooker, 5),
        [
            "item 11: 1",
            "1 at 2,0 facing 4 /mv 2,1,0.0/",
            "1 at 2,1 facing 4 /",
            "item 11 is 0",
            "",
        ]
    );
}

#[test]
fn a_hopper_takes_one_at_a_time() {
    let (mut room, _) = two("hopper");
    let (first, ear) = before_it(&mut room);
    use_it(&mut room, first);
    ear.take();
    use_it(&mut room, first);
    assert_eq!(ear.take(), [""; 0]);
    // It is shut again once whoever is in it has left the room.
    let (_, onlooker) = enter(&mut room, 2);
    cycles(&mut room, &onlooker, 2);
    room.apply(Command::Leave(first));
    onlooker.take();
    assert_eq!(cycles(&mut room, &onlooker, 1), ["moved 11"]);
}

#[test]
fn a_hopper_for_the_club_or_a_costume_takes_nobody_else() {
    for (kind, is_in_club, effect, notice) in [
        ("costume_hopper", true, 0, "notice 1"),
        ("club_hopper", false, 5, "notice 2"),
        ("costume_hopper", false, 5, "item 11 is 1"),
        ("club_hopper", true, 0, "item 11 is 1"),
    ] {
        let (mut room, _) = two(kind);
        let ear = Ear::default();
        let mut arrival = arrival(1, 1, &ear);
        arrival.keys = Keys {
            is_in_club,
            ..Keys::default()
        };
        arrival.effect = effect;
        let visit = arrival.visit;
        room.apply(Command::Enter(Box::new(arrival)));
        room.apply(Command::Walk(visit, at(2, 1)));
        cycles(&mut room, &ear, 6);
        use_it(&mut room, visit);
        assert_eq!(ear.take(), [notice], "{kind}");
    }
}

#[test]
fn whoever_was_to_go_by_a_hopper_that_is_gone_may_walk_on() {
    let (mut room, _) = two("hopper");
    let (visit, ear) = before_it(&mut room);
    use_it(&mut room, visit);
    room.apply(Command::PickUp(visit, ONE));
    cycles(&mut room, &ear, 2);
    room.apply(Command::Walk(visit, at(2, 2)));
    assert!(cycles(&mut room, &ear, 1)[0].contains("mv 2,2"));
}
