//! Booths, tiles and arrows, and going through them.

use std::sync::Arc;

use octane_game::furniture::{FloorItem, Kind, Mount, Owner, Stage};
use octane_game::{
    Arrangement, Command, Definition, Direction, Entry, Goal, Item, ItemId, Lead, Position, Room,
    Settings, VisitId,
};
use octane_runtime::Room as _;

use super::stage::{DOOR, Ear, Pages, arrival, at, enter, furnished, tick};

const ONE: ItemId = ItemId::new(11);
const OTHER: ItemId = ItemId::new(12);
const ELSEWHERE: ItemId = ItemId::new(99);

fn teleporter(
    kind: &str,
    (id, to): (ItemId, ItemId),
    position: Position,
    rotation: Direction,
) -> FloorItem {
    FloorItem {
        item: Item {
            id,
            definition: Arc::new(Definition {
                id: 1,
                title: String::new(),
                sprite: 1,
                name: kind.to_owned(),
                mount: Mount::Floor,
                width: 1,
                length: 1,
                height: if kind == "teleport" { 2.0 } else { 0.0 },
                heights: Vec::new(),
                allows_stacking: false,
                allows_walking: kind != "teleport",
                allows_sitting: false,
                allows_lying: false,
                is_invisible: false,
                states: 1,
                kind: Kind::named(kind),
                service: octane_game::furniture::Service::default(),
                drawing: octane_game::furniture::Drawing::default(),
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
            leads_to: Some(to),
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
        rotation,
    }
}

/// One at the top, two squares from the door, and another at the far end, both facing down.
fn pair(kind: &str, to: ItemId) -> (Room<Ear>, Pages) {
    let one = teleporter(kind, (ONE, to), at(2, 0), Direction::South);
    let other = teleporter(kind, (OTHER, ONE), at(4, 0), Direction::South);
    let others = (to == OTHER).then_some(other);
    let items = std::iter::once(one).chain(others);
    furnished(Settings::default(), Arrangement::new(items, [], false))
}

/// What somebody hears in so many cycles, each on a line.
fn cycles(room: &mut Room<Ear>, ear: &Ear, count: u32) -> Vec<String> {
    (0..count)
        .map(|_| {
            tick(room);
            ear.take().join(" | ")
        })
        .collect()
}

fn use_it(room: &mut Room<Ear>, visit: VisitId, id: ItemId) {
    room.apply(Command::Use(visit, id));
}

/// Walks up to a square and forgets what was heard of it.
fn stand(room: &mut Room<Ear>, visit: VisitId, ear: &Ear, to: Position) {
    room.apply(Command::Walk(visit, to));
    cycles(room, ear, 8);
}

#[test]
fn a_booth_takes_whoever_uses_it_to_the_other_one() {
    let (mut room, pages) = pair("teleport", OTHER);
    let (visit, ear) = enter(&mut room, 1);
    pages.take_goals();
    // From the door they walk up to it first.
    use_it(&mut room, visit, ONE);
    assert_eq!(
        cycles(&mut room, &ear, 12),
        [
            "0 at 0,1 facing 2 /mv 1,1,0.0/",
            "0 at 1,1 facing 2 /mv 2,1,0.0/",
            "item 11 is 1 | 0 at 2,1 facing 0 /mv 2,0,2.0/",
            "0 at 2,0 facing 0 /",
            "",
            "0 at 2,0 facing 0 / | item 11, to 12: 0 | heights have changed",
            "item 11 is 2 | item 12, to 11: 2 | heights have changed | 0 at 4,0 facing 4 /",
            "",
            "item 11 is 0 | item 12, to 11: 1 | heights have changed | 0 at 4,0 facing 4 /mv 4,1,0.0/",
            "0 at 4,1 facing 4 /",
            "item 12 is 0",
            "",
        ]
    );
    let goals = pages.take_goals();
    assert!(goals.contains(&(1, Goal::UseTeleporter)), "{goals:?}");
}

#[test]
fn a_tile_takes_whoever_steps_on_it() {
    let (mut room, _) = pair("teleporttile", OTHER);
    let (visit, ear) = enter(&mut room, 1);
    stand(&mut room, visit, &ear, at(1, 0));
    // It is on their way.
    room.apply(Command::Walk(visit, at(3, 0)));
    assert_eq!(
        cycles(&mut room, &ear, 7),
        [
            "0 at 1,0 facing 2 /mv 2,0,0.0/",
            "0 at 2,0 facing 2 /",
            "0 at 2,0 facing 2 / | item 11, to 12: 0 | heights have changed | item 11 is 2 | \
             item 12, to 11: 2 | heights have changed | 0 at 4,0 facing 4 /",
            "item 12, to 11: 1 | heights have changed | 0 at 4,0 facing 4 /mv 4,1,0.0/",
            "item 11 is 0 | 0 at 4,1 facing 4 /",
            "item 12 is 0",
            "",
        ]
    );
}

#[test]
fn an_arrow_takes_whoever_walks_no_further() {
    let (mut room, pages) = pair("arrow", OTHER);
    let (visit, ear) = enter(&mut room, 1);
    stand(&mut room, visit, &ear, at(1, 0));
    room.apply(Command::Walk(visit, at(3, 0)));
    let heard = cycles(&mut room, &ear, 5).join(" ");
    assert!(!heard.contains("item"), "they walk over it: {heard}");
    room.apply(Command::Walk(visit, at(2, 0)));
    assert_eq!(
        cycles(&mut room, &ear, 5),
        [
            "0 at 3,0 facing 6 /mv 2,0,0.0/",
            "item 11 is 2 | item 12 is 2 | 0 at 4,0 facing 0 /",
            "",
            "item 11 is 0 | item 12 is 0",
            "",
        ]
    );
    // That is no teleporter to a quest, as long as they stay in the room.
    let goals = pages.take_goals();
    assert!(!goals.contains(&(1, Goal::UseTeleporter)), "{goals:?}");
}

#[test]
fn the_hotel_is_asked_where_a_booth_leads_and_told_when_they_go() {
    let (mut room, pages) = pair("teleport", ELSEWHERE);
    let (visit, ear) = enter(&mut room, 1);
    let (_, onlooker) = enter(&mut room, 2);
    stand(&mut room, visit, &ear, at(2, 1));
    use_it(&mut room, visit, ONE);
    cycles(&mut room, &ear, 4);
    assert!(
        matches!(pages.take_all()[..], [Entry::Boarded(who, item)] if who == visit && item == ONE)
    );
    // They wait for as long as it takes, and go nowhere meanwhile.
    room.apply(Command::Walk(visit, at(4, 2)));
    assert_eq!(cycles(&mut room, &ear, 4), [""; 4]);
    room.apply(Command::Lead(visit, Lead::Away));
    onlooker.take();
    assert_eq!(cycles(&mut room, &ear, 1), ["item 11 is 2"]);
    assert!(matches!(pages.take_all()[..], [Entry::Departed(who)] if who == visit));
    room.apply(Command::Leave(visit));
    let heard = cycles(&mut room, &onlooker, 3).join(" ");
    assert_eq!(heard, "item 11 is 2 | removed 0 item 11 is 0 ");
}

#[test]
fn whoever_can_go_nowhere_steps_out_again() {
    let (mut room, pages) = pair("teleport", ELSEWHERE);
    let (visit, ear) = enter(&mut room, 1);
    stand(&mut room, visit, &ear, at(2, 1));
    use_it(&mut room, visit, ONE);
    cycles(&mut room, &ear, 4);
    pages.take_all();
    room.apply(Command::Lead(visit, Lead::Nowhere));
    assert_eq!(
        cycles(&mut room, &ear, 4),
        [
            "item 11, to 99: 1 | heights have changed | 0 at 2,0 facing 4 /mv 2,1,0.0/",
            "item 11 is 0 | 0 at 2,1 facing 4 /",
            "",
            "",
        ]
    );
    // They are free again.
    room.apply(Command::Walk(visit, at(4, 2)));
    assert!(cycles(&mut room, &ear, 1)[0].contains("mv"));
}

#[test]
fn people_come_in_by_a_booth_and_step_out() {
    let (mut room, _) = pair("teleport", ELSEWHERE);
    let (_, onlooker) = enter(&mut room, 2);
    let ear = Ear::default();
    let mut arrival = arrival(1, 1, &ear);
    arrival.by = Some(ONE);
    room.apply(Command::Enter(Box::new(arrival)));
    assert_eq!(
        onlooker.take(),
        ["users: 1", "1 at 2,0 facing 4 /", "item 11 is 2"]
    );
    assert_eq!(
        cycles(&mut room, &onlooker, 5),
        [
            "",
            "item 11, to 99: 1 | heights have changed | 1 at 2,0 facing 4 /mv 2,1,0.0/",
            "1 at 2,1 facing 4 /",
            "item 11 is 0",
            ""
        ]
    );
}

#[test]
fn people_come_in_by_the_door_if_the_booth_is_gone() {
    let (mut room, _) = pair("teleport", ELSEWHERE);
    let (_, onlooker) = enter(&mut room, 2);
    let mut arrival = arrival(1, 1, &Ear::default());
    arrival.by = Some(ELSEWHERE);
    room.apply(Command::Enter(Box::new(arrival)));
    let place = format!("1 at {},{}", DOOR.x, DOOR.y);
    assert!(onlooker.take().join(" ").contains(&place));
}

#[test]
fn two_do_not_step_into_a_booth_at_once() {
    let (mut room, _) = pair("teleport", OTHER);
    let (first, ear) = enter(&mut room, 1);
    stand(&mut room, first, &ear, at(3, 2));
    let (second, _) = enter(&mut room, 2);
    stand(&mut room, second, &ear, at(2, 1));
    use_it(&mut room, second, ONE);
    assert_eq!(ear.take(), ["item 11 is 1"]);
    use_it(&mut room, second, ONE);
    assert_eq!(ear.take(), [""; 0]);
}

#[test]
fn a_double_of_a_teleporter_is_not_linked() {
    let double = ItemId::new(ItemId::FIRST_DOUBLE);
    let one = teleporter("teleport", (ONE, OTHER), at(2, 0), Direction::South);
    let other = teleporter("teleport", (double, OTHER), at(4, 0), Direction::South);
    let arrangement = Arrangement::new([one, other], [], false);
    let (mut room, pages) = furnished(Settings::default(), arrangement);
    let (owner, ear) = enter(&mut room, 1);
    pages.take_all();
    for (one, other) in [(ONE, double), (double, ONE)] {
        ear.take();
        room.apply(Command::Relink(owner, one, other));
        assert_eq!(ear.take(), ["linked: false"]);
    }
    let written = pages.take_all();
    let is_linked = |entry: &Entry| matches!(entry, Entry::Relinked(..));
    assert!(!written.iter().any(is_linked), "{written:?}");
}

#[test]
fn only_two_of_ones_own_that_nobody_is_in_are_linked() {
    let (mut room, pages) = pair("teleport", OTHER);
    let (owner, ear) = enter(&mut room, 1);
    stand(&mut room, owner, &ear, at(2, 1));
    let (guest, other_ear) = enter(&mut room, 2);
    for (visit, ear, one, other) in [
        (guest, &other_ear, ONE, OTHER),
        (owner, &ear, ONE, ONE),
        (owner, &ear, ONE, ELSEWHERE),
    ] {
        ear.take();
        room.apply(Command::Relink(visit, one, other));
        assert_eq!(ear.take(), ["linked: false"]);
    }
    room.apply(Command::Relink(owner, ONE, OTHER));
    assert!(matches!(
        pages.take_all()[..],
        [Entry::Relinked(_, one, other)] if (one, other) == (ONE, OTHER)
    ));
    other_ear.take();
    room.apply(Command::Unlink(vec![ONE]));
    room.apply(Command::Link(owner, ONE, OTHER));
    assert_eq!(
        ear.take(),
        ["linked: true", "item 11, to 12: 0", "item 12, to 11: 0"]
    );
    assert_eq!(other_ear.take(), ["item 11, to 12: 0", "item 12, to 11: 0"]);

    use_it(&mut room, owner, ONE);
    ear.take();
    room.apply(Command::Relink(owner, ONE, OTHER));
    assert_eq!(ear.take(), ["linked: false"], "somebody steps into it");
}
