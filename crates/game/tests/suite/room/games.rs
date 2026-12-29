//! Clocks, teams and Battle Banzai.

use std::sync::Arc;

use polaris_game::furniture::{Dial, FloorItem};
use polaris_game::{
    Arrangement, Command, Direction, Entry, ItemId, Position, Results, Rights, Room, Score,
    Settings, VisitId, Voice,
};
use polaris_runtime::{Next, Room as _};

use super::building::{enter, item};
use super::stage::{Ear, Pages, at, furnished, line, tick};

pub(super) const CLOCK: ItemId = ItemId::new(1);
const RED_GATE: ItemId = ItemId::new(2);
const BLUE_GATE: ItemId = ItemId::new(3);
const COUNTER: ItemId = ItemId::new(4);
const SPHERE: ItemId = ItemId::new(5);
const PUCK: ItemId = ItemId::new(6);
/// The first tile. The others come after it, row by row.
const TILE: i32 = 20;

pub(super) const NOTHING: [&str; 0] = [];

/// What people ask of a clock.
pub(super) const START: i32 = 1;
pub(super) const SET: i32 = 2;

pub(super) fn thing(kind: &str, id: ItemId, position: Position, state: &str) -> FloorItem {
    let mut item = item(kind, id, state);
    let definition = Arc::make_mut(&mut item.definition);
    definition.height = 0.0;
    if kind.starts_with("game_") {
        definition.service.times = Dial::times("30,60,120");
    }
    FloorItem {
        item,
        position,
        rotation: Direction::East,
        z: 0.0,
    }
}

fn tile(number: i32, position: Position) -> FloorItem {
    let id = ItemId::new(TILE + number);
    thing("battlebanzai_tile", id, position, "0")
}

pub(super) fn clock(state: &str) -> FloorItem {
    thing("game_timer", CLOCK, at(0, 2), state)
}

/// Gates beside the door, a counter in the corner, a sphere, and a clock.
fn things() -> Vec<FloorItem> {
    vec![
        clock("30\t30"),
        thing("battlebanzai_gate_red", RED_GATE, at(1, 2), ""),
        thing("battlebanzai_gate_blue", BLUE_GATE, at(1, 0), ""),
        thing("battlebanzai_counter_red", COUNTER, at(0, 0), ""),
        thing("battlebanzai_sphere", SPHERE, at(1, 1), ""),
    ]
}

/// The tiles of a field of three by three, its middle one the fifth.
fn field() -> impl Iterator<Item = FloorItem> {
    let squares = (0..3).flat_map(|y| (2..5).map(move |x| at(x, y)));
    (0..).zip(squares).map(|(number, at)| tile(number, at))
}

pub(super) fn room_with(things: Vec<FloorItem>) -> (Room<Ear>, Pages) {
    let settings = Settings {
        idling: None,
        ..Settings::default()
    };
    furnished(settings, Arrangement::new(things, [], false))
}

/// Everything until the next cycle, and that, as a worker has a room do it.
pub(super) fn cycle(room: &mut Room<Ear>) {
    while let Some(due) = room.due() {
        room.reach(due);
    }
    tick(room);
}

/// What somebody hears in so many cycles, but for how high things stand and where people are.
pub(super) fn hear(room: &mut Room<Ear>, ear: &Ear, cycles: usize) -> Vec<String> {
    for _ in 0..cycles {
        cycle(room);
    }
    let heard = ear.take().into_iter();
    heard
        .filter(|heard| heard != "heights have changed" && !heard.contains(" facing "))
        .collect()
}

pub(super) fn use_clock(room: &mut Room<Ear>, visit: VisitId, what: i32) {
    room.apply(Command::UseAt(visit, CLOCK, what));
}

/// Walks somebody over these squares, one after the other.
pub(super) fn walk(room: &mut Room<Ear>, visit: VisitId, squares: &[(u16, u16)]) {
    for &(x, y) in squares {
        room.apply(Command::Walk(visit, at(x, y)));
        cycle(room);
        cycle(room);
    }
}

/// What was written down of scores.
pub(super) fn results(pages: &Pages) -> Vec<Results> {
    let entries = pages.take_all().into_iter();
    let results = entries.filter_map(|entry| match entry {
        Entry::Scored(results) => Some(results),
        _ => None,
    });
    results.collect()
}

#[test]
fn a_clock_is_set_to_the_next_time_and_after_the_last_to_the_first() {
    let (mut room, pages) = room_with(vec![clock("30\t30")]);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    for right in ["item 1: 60", "item 1: 120", "item 1: 30"] {
        use_clock(&mut room, one, SET);
        assert_eq!(hear(&mut room, &ear, 0), [right]);
    }
    let kept: Vec<_> = pages.take_all();
    let states = kept.iter().map(|entry| match entry {
        Entry::Changed(record) => record.state.as_str(),
        other => panic!("nothing else happens here: {other:?}"),
    });
    assert_eq!(states.collect::<Vec<_>>(), ["60\t60", "120\t120", "30\t30"]);

    let (two, _) = enter(&mut room, 2, Rights::None);
    use_clock(&mut room, two, SET);
    use_clock(&mut room, two, START);
    assert!(
        hear(&mut room, &ear, 4)
            .iter()
            .all(|heard| !heard.contains("item"))
    );
}

#[test]
fn a_clock_counts_each_second_and_stands_still_while_it_is_paused() {
    let (mut room, _) = room_with(vec![clock("30\t30")]);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    use_clock(&mut room, one, START);
    assert_eq!(hear(&mut room, &ear, 0), ["item 1: 30"]);
    assert_eq!(hear(&mut room, &ear, 4), ["item 1: 29", "item 1: 28"]);

    // It is only when a second is up that a clock finds that it is paused.
    use_clock(&mut room, one, START);
    assert_eq!(hear(&mut room, &ear, 6), NOTHING);
    use_clock(&mut room, one, START);
    assert_eq!(hear(&mut room, &ear, 3), ["item 1: 27", "item 1: 26"]);

    // Being set to another time it first goes back to the one it had.
    use_clock(&mut room, one, SET);
    assert_eq!(hear(&mut room, &ear, 0), NOTHING, "not while it goes");
    use_clock(&mut room, one, START);
    use_clock(&mut room, one, SET);
    assert_eq!(hear(&mut room, &ear, 6), ["item 1: 30"]);
}

#[test]
fn a_clock_that_counts_up_begins_with_nothing_each_time() {
    let up = thing("game_upcounter", CLOCK, at(0, 2), "7\t30");
    let (mut room, pages) = room_with(vec![up]);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    use_clock(&mut room, one, START);
    assert_eq!(
        hear(&mut room, &ear, 4),
        ["moved 1", "item 1: 1", "item 1: 2"]
    );
    use_clock(&mut room, one, START);
    use_clock(&mut room, one, SET);
    assert_eq!(hear(&mut room, &ear, 4), ["item 1 says 0"]);
    let kept = pages.take_all();
    let [Entry::Changed(record)] = &kept[..] else {
        panic!("it is written down once: {kept:?}")
    };
    assert_eq!(record.state, "0\t5999");
}

#[test]
fn somebody_steps_onto_a_gate_to_be_in_its_team_and_again_to_be_in_none() {
    let (mut room, pages) = room_with(things());
    let (one, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, one, &[(1, 2)]);
    assert_eq!(
        hear(&mut room, &ear, 0),
        ["0 wears 33", "you play", "item 2: 1"]
    );
    room.apply(Command::Say(one, Box::new(line(Voice::Talk, "hello"))));
    assert_eq!(
        hear(&mut room, &ear, 0),
        ["0 stops typing", "0 says hello in bubble 130"]
    );

    walk(&mut room, one, &[(1, 1), (1, 0)]);
    // All gates say how many are in their teams, and the one they are on does so once more.
    assert_eq!(
        hear(&mut room, &ear, 0),
        [
            "0 wears 0",
            "moved 2",
            "moved 3",
            "you play no more",
            "moved 3"
        ]
    );
    let plays = pages
        .take_all()
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Plays(_, plays) => Some(plays),
            _ => None,
        });
    assert_eq!(plays.collect::<Vec<_>>(), [true, false]);
}

#[test]
fn whoever_leaves_the_room_is_in_no_team_any_more() {
    let (mut room, _) = room_with(things());
    let (one, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, one, &[(1, 2)]);
    ear.take();
    let (_, other) = enter(&mut room, 2, Rights::None);
    room.apply(Command::Leave(one));
    assert_eq!(
        hear(&mut room, &other, 0),
        ["removed 0", "moved 2", "moved 3"]
    );
    let heard = ear.take();
    assert!(heard.contains(&"you play no more".to_owned()), "{heard:?}");
}

#[test]
fn a_round_goes_on_until_the_clock_is_through_and_its_gates_are_shut_meanwhile() {
    let mut things = things();
    things.extend(field());
    let (mut room, pages) = room_with(things);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    walk(&mut room, one, &[(1, 2), (1, 1)]);
    ear.take();
    use_clock(&mut room, one, START);
    let heard = hear(&mut room, &ear, 0);
    assert_eq!(heard[..3], ["item 1: 30", "item 20 is 1", "item 21 is 1"]);
    assert_eq!(heard[9..], ["item 28 is 1", "item 4 is 0", "item 5 is 1"]);

    // The sphere lights up with the third turn, after a second, and then shows who is ahead.
    assert_eq!(
        hear(&mut room, &ear, 2),
        ["item 5 is 3", "item 1: 29"],
        "the first two turns"
    );
    assert_eq!(
        hear(&mut room, &ear, 2),
        ["item 5 is 1", "item 5 is 3", "item 1: 28"]
    );

    // Nobody gets through a gate now.
    room.apply(Command::Walk(one, at(1, 2)));
    cycle(&mut room);
    let heard = ear.take();
    assert!(
        !heard.iter().any(|heard| heard.contains("/mv")),
        "{heard:?}"
    );

    walk(&mut room, one, &[(2, 1), (3, 1), (2, 1)]);
    let heard = hear(&mut room, &ear, 0);
    let tiles = heard.iter().filter(|heard| heard.starts_with("item 2"));
    let tiles: Vec<_> = tiles.collect();
    assert_eq!(tiles, ["item 23: 3", "item 24: 3", "item 23: 4"]);

    results(&pages);
    // Nobody has scored, so nobody has won and nothing flickers.
    let heard = hear(&mut room, &ear, 52);
    assert!(heard.contains(&"moved 1".to_owned()), "{heard:?}");
    assert!(heard.contains(&"moved 20".to_owned()), "a tile goes dark");
    assert!(
        !heard.contains(&"moved 23".to_owned()),
        "but not a taken one"
    );
    let [round] = &results(&pages)[..] else {
        panic!("one round was played")
    };
    let nothing = Score {
        user: 1,
        team: 1,
        score: 0,
        team_score: 0,
    };
    assert_eq!(round.scores, [nothing]);
    assert_eq!(
        round.game,
        "polaris.hotel.games.battlebanzai.BattleBanzaiGame"
    );
    walk(&mut room, one, &[(1, 1), (1, 2)]);
    assert!(hear(&mut room, &ear, 0).contains(&"you play no more".to_owned()));
}

/// The tiles around the middle one, ending beside it.
const ROUND: [(u16, u16); 8] = [
    (2, 0),
    (3, 0),
    (4, 0),
    (4, 1),
    (4, 2),
    (3, 2),
    (2, 2),
    (2, 1),
];

#[test]
fn whoever_closes_in_a_tile_has_it_and_a_full_field_ends_the_round() {
    let mut things = things();
    things[0] = clock("120\t120");
    things.extend(field());
    let (mut room, pages) = room_with(things);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    walk(&mut room, one, &[(1, 2), (1, 1)]);
    use_clock(&mut room, one, START);
    walk(&mut room, one, &ROUND);
    walk(&mut room, one, &ROUND);
    walk(&mut room, one, &ROUND[..7]);
    let heard = hear(&mut room, &ear, 0);
    assert!(heard.contains(&"item 4 is 7".to_owned()), "{heard:?}");
    results(&pages);

    room.apply(Command::Walk(one, at(2, 1)));
    let heard = hear(&mut room, &ear, 4);
    let own: Vec<_> = heard
        .iter()
        .filter(|heard| !heard.starts_with("item 1:") && *heard != "item 5 is 3")
        .take(5)
        .collect();
    // The counter says what it was before the tile closed in was counted. In the end their sphere is theirs, and
    // nobody waves who had nobody to play against.
    assert_eq!(
        own[..4],
        ["item 4 is 8", "item 23: 5", "item 24: 5", "item 5 is 7"]
    );
    assert_eq!(
        *own[4],
        (20..29)
            .map(|id| format!("{id}=0"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    let [round] = &results(&pages)[..] else {
        panic!("one round was played")
    };
    assert_eq!(round.scores[0].score, 9);

    let heard = hear(&mut room, &ear, 12);
    let flickers = heard.iter().filter(|heard| heard.starts_with("20="));
    let flickers: Vec<_> = flickers.map(|heard| &heard[..4]).collect();
    assert!(
        flickers.ends_with(&["20=5", "20=0", "20=5"]),
        "{flickers:?}"
    );
    assert_eq!(heard.last().unwrap(), "item 5 is 0");
}

#[test]
fn whoever_wins_against_others_waves() {
    let mut things = things();
    things.push(tile(0, at(2, 1)));
    let (mut room, _) = room_with(things);
    let (one, _) = enter(&mut room, 1, Rights::Given);
    walk(&mut room, one, &[(1, 2), (2, 2), (3, 2)]);
    let (two, ear) = enter(&mut room, 2, Rights::None);
    walk(&mut room, two, &[(1, 0), (2, 0)]);
    use_clock(&mut room, one, START);
    ear.take();
    walk(&mut room, one, &[(2, 1), (3, 1), (2, 1)]);
    // Another team takes a tile that is not locked, and has to begin again.
    walk(&mut room, one, &[(3, 2)]);
    walk(&mut room, two, &[(2, 1), (3, 0), (2, 1), (3, 0), (2, 1)]);
    let heard = hear(&mut room, &ear, 3);
    let tiles = heard.iter().filter(|heard| heard.starts_with("item 20"));
    let right = [
        "item 20: 3",
        "item 20: 4",
        "item 20: 9",
        "item 20: 10",
        "item 20: 11",
    ];
    assert_eq!(tiles.collect::<Vec<_>>(), right);
    assert!(heard.contains(&"1 does 1".to_owned()), "{heard:?}");
    assert!(!heard.contains(&"0 does 1".to_owned()));
    assert!(heard.contains(&"item 5 is 9".to_owned()));
}

#[test]
fn picking_up_the_clock_ends_the_round() {
    let mut things = things();
    things.push(tile(0, at(2, 1)));
    let (mut room, pages) = room_with(things);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    walk(&mut room, one, &[(1, 2), (1, 1)]);
    use_clock(&mut room, one, START);
    hear(&mut room, &ear, 6);
    pages.take_all();
    room.apply(Command::PickUp(one, CLOCK));
    let entries = pages.take_all();
    let state = entries.iter().find_map(|entry| match entry {
        Entry::PickedUp(_, item) => Some(item.state.clone()),
        _ => None,
    });
    assert_eq!(state.as_deref(), Some("30\t30"));
    assert!(
        entries
            .iter()
            .any(|entry| matches!(entry, Entry::Scored(_)))
    );
    let heard = hear(&mut room, &ear, 6);
    assert!(
        !heard.iter().any(|heard| heard.starts_with("item 1")),
        "{heard:?}"
    );
}

/// A room with nothing but a puck in it, and maybe more.
fn rink(more: Vec<FloorItem>) -> (Room<Ear>, Pages) {
    let mut things = vec![thing("battlebanzai_puck", PUCK, at(1, 1), "")];
    things.extend(more);
    room_with(things)
}

#[test]
fn a_puck_goes_five_squares_and_bounces_off_the_walls() {
    let (mut room, pages) = rink(vec![]);
    let (one, ear) = enter(&mut room, 1, Rights::None);
    room.apply(Command::Walk(one, at(1, 1)));
    cycle(&mut room);
    ear.take();
    let slides = |ear: &Ear| {
        let heard = ear.take().into_iter();
        let slides: Vec<_> = heard.filter(|heard| heard.starts_with("6 ")).collect();
        slides
    };
    // A step every hundred and fifty thousandths of a second, whenever the cycles begin.
    cycle(&mut room);
    let mut gone = slides(&ear);
    cycle(&mut room);
    gone.extend(slides(&ear));
    cycle(&mut room);
    gone.extend(slides(&ear));
    assert_eq!(gone.len(), 5, "{gone:?}");
    assert!(
        gone[2].contains("4,1") && gone[3].contains("3,1"),
        "{gone:?}"
    );
    assert_eq!(
        pages.take_all().len(),
        1,
        "it is written down where it lies"
    );
}

#[test]
fn only_whoever_is_beside_a_puck_hits_it_by_clicking_it() {
    let (mut room, _) = rink(vec![]);
    let (one, ear) = enter(&mut room, 1, Rights::None);
    let (two, _) = enter(&mut room, 2, Rights::None);
    walk(&mut room, two, &[(1, 0), (2, 0), (3, 0)]);
    ear.take();
    room.apply(Command::Use(two, PUCK));
    assert_eq!(hear(&mut room, &ear, 1), NOTHING);
    room.apply(Command::Use(one, PUCK));
    assert_ne!(hear(&mut room, &ear, 1), NOTHING);
}

#[test]
fn a_puck_that_can_go_nowhere_lies_still() {
    let walls = [
        (0, 0),
        (1, 0),
        (2, 0),
        (0, 2),
        (1, 2),
        (2, 2),
        (2, 1),
        (0, 1),
    ];
    let walls = (30..).zip(walls).map(|(id, (x, y))| {
        let mut wall = thing("default", ItemId::new(id), at(x, y), "");
        Arc::make_mut(&mut wall.item.definition).allows_stacking = false;
        wall
    });
    let (mut room, pages) = rink(walls.collect());
    let (one, ear) = enter(&mut room, 1, Rights::None);
    room.apply(Command::Use(one, PUCK));
    assert_eq!(hear(&mut room, &ear, 3), NOTHING);
    assert_eq!(pages.take_all().len(), 1);
}

#[test]
fn a_teleporter_takes_whoever_steps_onto_it_to_another_one() {
    let teleporter = |id, at| thing("battlebanzai_random_teleport", ItemId::new(id), at, "");
    let (mut room, _) = room_with(vec![teleporter(8, at(1, 1)), teleporter(9, at(4, 2))]);
    let (one, ear) = enter(&mut room, 1, Rights::None);
    room.apply(Command::Walk(one, at(1, 1)));
    cycle(&mut room);
    let mut heard = ear.take();
    for _ in 0..5 {
        cycle(&mut room);
        // They cannot get away in the meantime.
        room.apply(Command::Walk(one, at(1, 0)));
        heard.extend(ear.take());
    }
    let states = heard.iter().filter(|heard| heard.starts_with("item"));
    assert_eq!(
        states.collect::<Vec<_>>(),
        ["item 8 is 1", "item 9 is 1", "item 8 is 0", "item 9 is 0"]
    );
    assert!(
        heard.iter().any(|heard| heard.starts_with("0 at 4,2")),
        "{heard:?}"
    );
}

#[test]
fn a_teleporter_without_another_does_nothing() {
    let only = thing("battlebanzai_random_teleport", ItemId::new(8), at(1, 1), "");
    let (mut room, _) = room_with(vec![only]);
    let (one, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, one, &[(1, 1), (2, 1)]);
    let heard = ear.take();
    assert!(
        heard.iter().any(|heard| heard.starts_with("0 at 2,1")),
        "{heard:?}"
    );
}

#[test]
fn a_tile_lies_on_the_bare_floor_and_is_not_turned_where_it_lies() {
    let there = thing("default", ItemId::new(9), at(3, 1), "");
    let first = tile(0, at(2, 1));
    let (mut room, _) = room_with(vec![there, first.clone()]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    let mut move_to = |to, way| {
        room.apply(Command::Move(one, first.item.id, to, way));
        hear(&mut room, &ear, 0)
    };
    let moved = |heard: &[String]| !heard.contains(&"refused".to_owned());
    assert!(!moved(&move_to(at(3, 1), Direction::East)));
    assert!(!moved(&move_to(at(2, 1), Direction::South)));
    assert!(moved(&move_to(at(4, 1), Direction::East)));
}

#[test]
fn a_clock_that_counts_up_has_nothing_on_it_when_the_room_opens_again() {
    let up = thing("game_upcounter", CLOCK, at(0, 2), "0\t5999");
    let settings = Settings {
        idling: None,
        ..Settings::default()
    };
    let (mut room, pages) = furnished(settings, Arrangement::new([up], [], false));
    let (one, _) = enter(&mut room, 1, Rights::Given);
    use_clock(&mut room, one, START);
    hear(&mut room, &Ear::default(), 4);
    room.apply(Command::Leave(one));
    pages.take_all();
    while tick(&mut room) == Next::Run {}
    let kept = pages.take_all();
    let states: Vec<_> = kept
        .iter()
        .filter_map(|entry| match entry {
            Entry::Changed(record) => Some(record.state.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(states, ["0\t5999"]);
}
