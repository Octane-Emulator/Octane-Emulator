//! Freeze.

use octane_game::furniture::FloorItem;
use octane_game::{Arrangement, Command, FreezeRules, ItemId, Rights, Room, Settings, VisitId};
use octane_runtime::Room as _;

use super::building::enter;
use super::games::{CLOCK, START, clock, cycle, hear, results, thing, use_clock, walk};
use super::stage::{Ear, Pages, at, furnished};

const RED_GATE: ItemId = ItemId::new(2);
const BLUE_GATE: ItemId = ItemId::new(3);
const COUNTER: ItemId = ItemId::new(4);
const EXIT: ItemId = ItemId::new(5);
const BLOCK: ItemId = ItemId::new(6);

/// The tiles of a field of three by three, the first of which has this number.
const TILE: i32 = 20;
const MIDDLE: ItemId = ItemId::new(24);

/// Gates beside the door with an exit between them, a counter in the corner, a clock, and a field.
fn things() -> Vec<FloorItem> {
    let squares = (0..3).flat_map(|y| (2..5).map(move |x| at(x, y)));
    let tiles = (TILE..).zip(squares);
    let tiles = tiles.map(|(id, at)| thing("freeze_tile", ItemId::new(id), at, ""));
    let mut things = vec![
        clock("120\t120"),
        thing("freeze_gate_red", RED_GATE, at(1, 2), ""),
        thing("freeze_gate_blue", BLUE_GATE, at(1, 0), ""),
        thing("freeze_counter_red", COUNTER, at(0, 0), ""),
        thing("freeze_exit", EXIT, at(1, 1), ""),
    ];
    things.extend(tiles);
    things
}

fn field(things: Vec<FloorItem>, freeze: FreezeRules) -> (Room<Ear>, Pages) {
    let settings = Settings {
        idling: None,
        freeze,
        ..Settings::default()
    };
    furnished(settings, Arrangement::new(things, [], false))
}

fn throw(room: &mut Room<Ear>, visit: VisitId, at: ItemId) {
    room.apply(Command::Use(visit, at));
}

/// Somebody in the red team in the middle of the field, with a round going on.
fn red(room: &mut Room<Ear>) -> (VisitId, Ear) {
    let (one, ear) = enter(room, 1, Rights::Given);
    walk(room, one, &[(1, 2), (2, 1), (3, 1)]);
    use_clock(room, one, START);
    cycle(room);
    ear.take();
    (one, ear)
}

/// What is told of the field, but for the clock and the counter.
fn on_the_field(heard: Vec<String>) -> Vec<String> {
    let is_other = |heard: &String| heard.starts_with("item 1:") || heard.starts_with("item 4 ");
    heard.into_iter().filter(|heard| !is_other(heard)).collect()
}

#[test]
fn a_snowball_bursts_after_two_seconds_and_freezes_whoever_threw_it_as_well() {
    let (mut room, pages) = field(things(), FreezeRules::default());
    let (one, ear) = red(&mut room);
    throw(&mut room, one, MIDDLE);
    // There is one already, and they have no other.
    throw(&mut room, one, MIDDLE);
    assert_eq!(hear(&mut room, &ear, 0), ["item 24: 1000"]);
    // The middle comes first, and then the sides.
    assert_eq!(
        on_the_field(hear(&mut room, &ear, 4)),
        [
            "item 24: 11000",
            "0 has 2 lives",
            "0 wears 12",
            "item 21: 11100",
            "item 25: 11100",
            "item 27: 11100",
            "item 23: 11100",
            "item 24 is 11000",
        ]
    );
    room.apply(Command::Walk(one, at(4, 2)));
    assert_eq!(
        on_the_field(hear(&mut room, &ear, 2)),
        [
            "item 24 is 0",
            "moved 24",
            "moved 21",
            "moved 25",
            "moved 27",
            "moved 23"
        ]
    );
    assert_eq!(on_the_field(hear(&mut room, &ear, 10)), ["0 wears 40"]);
    assert_eq!(pages.take_feats(), [""; 0], "it counts for nobody");
}

#[test]
fn a_tile_is_only_thrown_at_by_whoever_is_on_it_and_plays() {
    let (mut room, _) = field(things(), FreezeRules::default());
    let (one, ear) = red(&mut room);
    throw(&mut room, one, ItemId::new(TILE));
    let (two, _) = enter(&mut room, 2, Rights::None);
    walk(&mut room, two, &[(1, 1), (2, 1)]);
    ear.take();
    throw(&mut room, two, ItemId::new(TILE + 3));
    assert_eq!(on_the_field(hear(&mut room, &ear, 6)), [""; 0]);
}

#[test]
fn whoever_is_hit_three_times_is_out_and_is_taken_to_an_exit() {
    let (mut room, pages) = field(things(), FreezeRules::default());
    let (two, other) = enter(&mut room, 2, Rights::None);
    walk(&mut room, two, &[(1, 0), (2, 0), (3, 0)]);
    let (one, ear) = red(&mut room);
    let mut heard = Vec::new();
    for hit in 1..=3 {
        throw(&mut room, one, MIDDLE);
        walk(&mut room, one, &[(4, 2)]);
        heard.extend(hear(&mut room, &ear, 4));
        let counted = format!("item 4 is {}", 10 * hit);
        heard.extend(hear(&mut room, &ear, 2));
        assert!(heard.contains(&counted), "{counted}: {heard:?}");
        if hit < 3 {
            heard.extend(hear(&mut room, &ear, 10));
            walk(&mut room, one, &[(3, 1)]);
        }
    }
    let lives = heard.iter().filter(|heard| heard.ends_with("lives"));
    let right = ["0 has 2 lives", "0 has 1 lives", "0 has 0 lives"];
    assert_eq!(lives.collect::<Vec<_>>(), right);

    other.take();
    let mut heard = Vec::new();
    for _ in 0..18 {
        cycle(&mut room);
        heard.extend(other.take());
    }
    let own = heard.iter().filter(|heard| {
        let is_own = heard.starts_with("0 wears") || heard.starts_with("you");
        is_own || heard.starts_with("0 at") || heard.starts_with("item 5")
    });
    let mut own: Vec<_> = own.collect();
    own.dedup();
    let right = [
        "0 wears 0",
        "you play no more",
        "0 wears 4",
        "item 5 is 1",
        "0 at 1,1 facing 2 /",
        "0 wears 0",
    ];
    assert_eq!(own, right);

    // The other team has won, and whoever has scored in it waves.
    room.apply(Command::PickUp(one, CLOCK));
    use_clock(&mut room, one, START);
    use_clock(&mut room, one, START);
    room.apply(Command::UseAt(one, CLOCK, 2));
    assert!(other.take().contains(&"1 does 1".to_owned()));
    let [round] = &results(&pages)[..] else {
        panic!("one round was played")
    };
    assert_eq!(round.game, "polaris.hotel.games.freeze.FreezeGame");
    let scores: Vec<_> = round.scores.iter().map(|s| (s.user, s.score)).collect();
    assert_eq!(scores, [(1, 30)]);
    let feats = pages.take_feats();
    let hits = ["1 FreezePlayer +10", "2 EsA +1"].repeat(3);
    assert_eq!(feats[..6], hits);
    let end = [
        "0 GameAuthorExperience +30 if here",
        "1 GamePlayerExperience +1",
        "1 FreezeWinner +30",
        "1 FreezePlayer +1",
    ];
    assert_eq!(feats[6..], end);
}

/// The middle of the field with a block on it, and somebody beside that.
fn blocked(finds_in: i32) -> (Room<Ear>, VisitId, Ear) {
    let mut things = things();
    let mut block = thing("freeze_block", BLOCK, at(3, 1), "");
    block.z = 0.1;
    things.push(block);
    let rules = FreezeRules {
        finds_in,
        ..FreezeRules::default()
    };
    let (mut room, _) = field(things, rules);
    let (one, ear) = enter(&mut room, 1, Rights::Given);
    walk(&mut room, one, &[(1, 2), (2, 2)]);
    use_clock(&mut room, one, START);
    ear.take();
    // It is in the way.
    room.apply(Command::Walk(one, at(3, 1)));
    cycle(&mut room);
    let heard = ear.take();
    assert!(
        !heard.iter().any(|heard| heard.contains("/mv")),
        "{heard:?}"
    );
    throw(&mut room, one, BLOCK);
    walk(&mut room, one, &[(1, 1)]);
    let heard = hear(&mut room, &ear, 1);
    assert!(heard.contains(&"item 24: 1000".to_owned()), "{heard:?}");
    (room, one, ear)
}

#[test]
fn a_snowball_breaks_a_block_and_opens_the_way() {
    let (mut room, one, ear) = blocked(0);
    let mut heard = hear(&mut room, &ear, 3);
    assert!(heard.contains(&"item 6 is 1000".to_owned()), "{heard:?}");
    heard.extend(hear(&mut room, &ear, 2));
    assert!(heard.contains(&"item 4 is 1".to_owned()), "{heard:?}");
    walk(&mut room, one, &[(2, 1), (3, 1)]);
    let heard = hear(&mut room, &ear, 2);
    assert!(!heard.iter().any(|heard| heard.starts_with("item 6")));
}

#[test]
fn whoever_steps_onto_a_broken_block_has_what_is_in_it() {
    let (mut room, one, ear) = blocked(100);
    let heard = hear(&mut room, &ear, 3);
    let what = heard
        .iter()
        .find_map(|heard| heard.strip_prefix("item 6 is "));
    let what: i32 = what.unwrap().parse().unwrap();
    assert!((2000..8000).contains(&what), "{what}");
    walk(&mut room, one, &[(2, 1), (3, 1)]);
    let heard = hear(&mut room, &ear, 2);
    if (6000..7000).contains(&what) {
        // They have as many lives as they need, and leave it there.
        assert!(!heard.iter().any(|heard| heard.starts_with("item 6")));
    } else {
        let taken = format!("item 6: {}", what + 10_000);
        assert!(heard.contains(&taken), "{taken}: {heard:?}");
        assert!(heard.contains(&"item 4 is 4".to_owned()), "{heard:?}");
    }
}

#[test]
fn whoever_is_on_the_field_without_a_team_has_to_leave_it() {
    let (mut room, _) = field(things(), FreezeRules::default());
    let (_, ear) = {
        let (two, ear) = enter(&mut room, 2, Rights::None);
        walk(&mut room, two, &[(1, 1), (2, 1), (4, 1)]);
        (two, ear)
    };
    red(&mut room);
    let mut heard = Vec::new();
    for _ in 0..8 {
        cycle(&mut room);
        heard.extend(ear.take());
    }
    assert!(
        heard.contains(&"0 at 1,1 facing 2 /".to_owned()),
        "{heard:?}"
    );
    assert_eq!(heard.iter().filter(|h| *h == "0 wears 0").count(), 1);
}

#[test]
fn a_second_gate_shows_only_those_the_first_has_no_room_for() {
    let mut things = things();
    things.push(thing("freeze_gate_red", ItemId::new(9), at(4, 0), ""));
    things.retain(|thing| thing.item.id != ItemId::new(22));
    let (mut room, _) = field(things, FreezeRules::default());
    let (one, ear) = red(&mut room);
    use_clock(&mut room, one, START);
    room.apply(Command::UseAt(one, CLOCK, 2));
    let heard = hear(&mut room, &ear, 0);
    let gates = heard
        .iter()
        .filter(|h| h.starts_with("item 2 ") || h.starts_with("item 9 "));
    assert_eq!(gates.collect::<Vec<_>>(), ["item 2 is 1", "item 9 is 0"]);
}

/// Ends the round that goes on.
fn end_round(room: &mut Room<Ear>, visit: VisitId) {
    use_clock(room, visit, START);
    room.apply(Command::UseAt(visit, CLOCK, 2));
}

#[test]
fn a_snowball_of_the_last_round_does_not_burst_in_the_next() {
    let (mut room, _) = field(things(), FreezeRules::default());
    let (one, ear) = red(&mut room);
    throw(&mut room, one, MIDDLE);
    end_round(&mut room, one);
    use_clock(&mut room, one, START);
    ear.take();
    let heard = hear(&mut room, &ear, 6);
    assert!(!heard.contains(&"0 has 2 lives".to_owned()), "{heard:?}");
    assert!(!heard.contains(&"item 21: 11100".to_owned()), "{heard:?}");
}

#[test]
fn whoever_was_out_and_plays_again_by_then_is_not_taken_off_the_field() {
    let (mut room, _) = field(things(), FreezeRules::default());
    let (two, other) = enter(&mut room, 2, Rights::None);
    walk(&mut room, two, &[(1, 0), (2, 0), (3, 0)]);
    let (one, ear) = red(&mut room);
    for _ in 1..=3 {
        walk(&mut room, one, &[(3, 1)]);
        throw(&mut room, one, MIDDLE);
        walk(&mut room, one, &[(4, 2)]);
        hear(&mut room, &ear, 6);
        other.take();
        let mut heard = Vec::new();
        for _ in 0..10 {
            heard = hear(&mut room, &other, 1);
            if heard.contains(&"0 wears 4".to_owned()) {
                break;
            }
        }
        if heard.contains(&"0 wears 4".to_owned()) {
            break;
        }
    }
    end_round(&mut room, one);
    room.apply(Command::Walk(two, at(1, 0)));
    let heard = hear(&mut room, &other, 3);
    assert!(heard.contains(&"you play".to_owned()), "{heard:?}");
    for _ in 0..8 {
        cycle(&mut room);
    }
    let heard = other.take();
    assert!(!heard.contains(&"0 wears 0".to_owned()), "{heard:?}");
    assert!(
        !heard.iter().any(|heard| heard.starts_with("0 at 1,1")),
        "{heard:?}"
    );
}
