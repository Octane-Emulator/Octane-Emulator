//! Conditions about the time, and about where furniture is and which state it is in.

use jiff::Timestamp;
use jiff::tz::{Offset, TimeZone};
use polaris_game::furniture::FloorItem;
use polaris_game::furniture::wired::{
    Check, Comparison, DateRange, Days, Extent, FurniSource, Hours, Onlookers, Order, Picks,
    PlaceCheck, Quantifier, Radius, Setup, Span, Timing, Trigger, UserSource, Veil, Zone,
};
use polaris_game::{ItemId, Position, WiredRules};

use super::super::stage::{at, enter, settle};
use super::looks::{WINDOW, veils, with_a_window};
use super::{CARPET, FURNITURE, LAMP, Stage, news, picked, piece, says, tells, toggles, wants};

/// One more thing, beside the stack.
const CRATE: i32 = 3;

/// The lamp and the carpet two columns and a row from the stack, and a crate beside it.
fn things() -> Vec<FloorItem> {
    vec![
        piece(LAMP, "default", 3, FURNITURE, 1.0),
        piece(CARPET, "default", 1, FURNITURE, 0.0),
        piece(CRATE, "default", 3, at(3, 1), 1.0),
    ]
}

/// Whether a stack with a condition goes off when somebody says so, with these things in the room.
fn is_met_among(floor: Vec<FloorItem>, is_negated: bool, check: Check) -> bool {
    let stack = [
        says("go"),
        wants(is_negated, check),
        super::effect(tells("yes")),
    ];
    let mut stage = Stage::around(floor, &[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    news(&ear).contains(&"0 whispers yes".to_owned())
}

fn is_met(is_negated: bool, check: PlaceCheck) -> bool {
    is_met_among(things(), is_negated, Check::Place(check))
}

fn near(ids: &[i32], comparison: Comparison, radius: &str, quantifier: Quantifier) -> PlaceCheck {
    PlaceCheck::Near {
        picks: picked(ids),
        comparison,
        radius: Radius::typed(radius),
        quantifier,
    }
}

#[test]
fn how_far_furniture_is_counts_from_the_trigger() {
    // The crate is a row and a column away, the lamp a row and two columns.
    let is =
        |ids: &[i32], radius: &str, of| is_met(false, near(ids, Comparison::Equal, radius, of));
    assert!(is(&[CRATE], "1.42", Quantifier::All));
    assert!(!is(&[CRATE], "1.41", Quantifier::All));
    assert!(!is(&[CRATE, LAMP], "2", Quantifier::All));
    assert!(is(&[CRATE, LAMP], "2", Quantifier::Any));
    assert!(is(&[CRATE, LAMP], "2.24", Quantifier::All));

    let further = near(&[LAMP], Comparison::Greater, "2.2", Quantifier::All);
    assert!(is_met(false, further.clone()));
    assert!(!is_met(true, further));
    // Exactly as far is neither nearer nor further.
    for comparison in [Comparison::Less, Comparison::Greater] {
        let at_the_box = near(&[10], comparison, "0", Quantifier::All);
        assert!(!is_met(false, at_the_box));
    }
}

#[test]
fn not_near_is_asked_of_each_piece() {
    let is_outside = |ids: &[i32], of| is_met(true, near(ids, Comparison::Equal, "2", of));
    assert!(is_outside(&[LAMP], Quantifier::All));
    assert!(!is_outside(&[LAMP, CRATE], Quantifier::All));
    assert!(
        is_outside(&[LAMP, CRATE], Quantifier::Any),
        "one of them is"
    );
    // With nothing to ask it of it is so of all of it, whichever way it is asked.
    for is_negated in [false, true] {
        let of_nothing = |of| is_met(is_negated, near(&[99], Comparison::Equal, "2", of));
        assert!(of_nothing(Quantifier::All));
        assert!(!of_nothing(Quantifier::Any));
    }
}

#[test]
fn pieces_are_as_high_as_each_other_or_not() {
    let level = |is_negated, ids: &[i32], quantifier| {
        let picks = picked(ids);
        is_met(is_negated, PlaceCheck::Level { picks, quantifier })
    };
    let (all, any) = (Quantifier::All, Quantifier::Any);
    assert!(level(false, &[LAMP, CRATE], all));
    assert!(!level(false, &[LAMP, CRATE, CARPET], all));
    assert!(level(false, &[LAMP, CARPET, CRATE], any), "two of them are");
    assert!(!level(false, &[LAMP, CARPET], any));

    assert!(level(true, &[LAMP, CRATE, CARPET], all));
    assert!(!level(true, &[LAMP, CRATE], all));
    assert!(level(true, &[LAMP, CARPET], any), "no two of them are");
    assert!(!level(true, &[LAMP, CARPET, CRATE], any));

    // One by itself is as high as all there is, but there is no other to be as high as, or not.
    assert!(level(false, &[LAMP], all));
    assert!(!level(false, &[LAMP], any));
    for of in [all, any] {
        assert!(!level(true, &[LAMP], of));
        assert!(!level(false, &[99], of), "of nothing it is never so");
        assert!(!level(true, &[99], of));
    }
}

#[test]
fn how_high_furniture_is_counts_to_the_hundredth() {
    let high = |z: f64, comparison, hundredths| {
        let floor = vec![piece(LAMP, "default", 3, FURNITURE, z)];
        let check = PlaceCheck::High {
            picks: picked(&[LAMP]),
            comparison,
            hundredths,
            quantifier: Quantifier::All,
        };
        is_met_among(floor, false, Check::Place(check))
    };
    assert!(high(1.005, Comparison::Equal, 101), "up from half way");
    assert!(high(1.004, Comparison::Equal, 100));
    assert!(high(0.5, Comparison::Less, 51));
    assert!(!high(0.5, Comparison::Less, 50));
    assert!(high(0.5, Comparison::Greater, 49));
}

#[test]
fn something_around_the_trigger_is_in_a_state() {
    let beside = |state: &str, like: &[i32], floor: Vec<FloorItem>| {
        let check = PlaceCheck::Beside {
            items: like.iter().copied().map(ItemId::new).collect(),
            state: state.to_owned(),
        };
        is_met_among(floor, false, Check::Place(check))
    };
    let with = |id, position: Position, state: &str| {
        let mut thing = piece(id, "default", 3, position, 0.0);
        thing.item.state = state.to_owned();
        thing
    };
    assert!(beside("On", &[], vec![with(1, at(3, 1), "On")]));
    assert!(
        !beside("on", &[], vec![with(1, at(3, 1), "On")]),
        "by its capitals"
    );
    assert!(!beside("On", &[], vec![with(1, at(2, 1), "On")]), "too far");
    assert!(
        !beside("On", &[], vec![with(1, at(4, 0), "On")]),
        "on its own square"
    );

    // Only what is like something that was picked counts, as long as any of that is there.
    let mut other = with(2, at(2, 2), "");
    let mut definition = (*other.item.definition).clone();
    definition.id = 77;
    other.item.definition = std::sync::Arc::new(definition);
    let floor = || vec![with(1, at(3, 1), "On"), other.clone()];
    assert!(!beside("On", &[2], floor()));
    assert!(beside("On", &[2, 1], floor()));
    assert!(beside("On", &[99], floor()));
}

#[test]
fn a_piece_that_reaches_a_square_beside_the_trigger_is_beside_it() {
    let mut long = piece(1, "default", 3, at(1, 1), 0.0);
    let mut definition = (*long.item.definition).clone();
    definition.width = 3;
    long.item.definition = std::sync::Arc::new(definition);
    let check = PlaceCheck::Beside {
        items: Vec::new(),
        state: "0".to_owned(),
    };
    assert!(is_met_among(vec![long], false, Check::Place(check)));
}

/// Whether somebody is on something that is in a state.
fn is_on(state: &str, picks: Picks) -> PlaceCheck {
    PlaceCheck::Under {
        picks,
        users: UserSource::Trigger,
        quantifier: Quantifier::All,
        state: state.to_owned(),
    }
}

#[test]
fn somebody_is_on_furniture_that_is_in_a_state() {
    let check = |state| wants(false, Check::Place(is_on(state, picked(&[LAMP, CARPET]))));
    let stacks: [&[Setup]; 2] = [
        &[says("one"), check("1"), super::effect(tells("on one"))],
        &[says("any"), check(""), super::effect(tells("on any"))],
    ];
    let mut stage = Stage::with(&stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    let told = |stage: &mut Stage, key: &str| {
        stage.say(visit, key);
        let heard = news(&ear);
        heard.into_iter().find(|line| line.contains("whispers"))
    };
    assert_eq!(told(&mut stage, "any"), None, "they are at the door");
    settle(&mut stage.room, visit, FURNITURE);
    assert_eq!(
        told(&mut stage, "any").as_deref(),
        Some("0 whispers on any")
    );
    assert_eq!(told(&mut stage, "one"), None);
}

#[test]
fn whoever_steps_onto_furniture_is_on_it_by_then() {
    let steps_on = Setup::Trigger(Trigger::WalksOn(picked(&[LAMP])));
    let this = Picks {
        source: FurniSource::Trigger,
        items: Vec::new(),
    };
    let is_on = wants(false, Check::Place(is_on("0", this)));
    let mut stage = Stage::with(&[&[steps_on, is_on, super::effect(tells("welcome"))]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, FURNITURE);
    let heard = news(&ear);
    assert!(
        heard.contains(&"0 whispers welcome".to_owned()),
        "{heard:?}"
    );
}

#[test]
fn how_much_is_seen_counts_as_whoever_sets_it_off_sees_it() {
    let seen = |is_negated, order, opacity| {
        wants(
            is_negated,
            Check::Place(PlaceCheck::Seen {
                picks: picked(&[LAMP, CARPET]),
                order,
                opacity,
            }),
        )
    };
    let everybody = Onlookers {
        is_everybody: true,
        users: UserSource::Trigger,
    };
    let stacks: [&[Setup]; 4] = [
        &[
            says("dim"),
            veils(&[LAMP, CARPET], Veil::new(60, false, 0), everybody),
        ],
        &[
            says("mine"),
            veils(&[LAMP], Veil::new(0, false, 0), Onlookers::default()),
        ],
        &[
            says("ask"),
            seen(false, Order::Same, 40),
            super::effect(tells("forty")),
        ],
        &[
            says("ask"),
            seen(true, Order::Same, 100),
            super::effect(tells("not whole")),
        ],
    ];
    let mut stage = Stage::with(&stacks);
    let (one, first) = enter(&mut stage.room, 2);
    settle(&mut stage.room, one, at(1, 0));
    let (other, second) = enter(&mut stage.room, 3);
    let whispers = |ear: &super::Ear| -> Vec<String> {
        let heard = news(ear).into_iter();
        heard.filter(|line| line.contains("whispers")).collect()
    };
    stage.say(one, "ask");
    assert!(whispers(&first).is_empty(), "all of it is seen");
    stage.say(one, "dim");
    first.take();
    stage.ticks(1, &first);
    stage.say(one, "ask");
    assert_eq!(
        whispers(&first),
        ["0 whispers forty", "0 whispers not whole"]
    );

    // Who sees all of the lamp again sees some of either, so neither is so of all of it.
    stage.say(one, "mine");
    stage.ticks(1, &first);
    first.take();
    stage.say(one, "ask");
    assert!(whispers(&first).is_empty(), "neither is so of all");
    second.take();
    stage.say(other, "ask");
    assert_eq!(
        whispers(&second),
        ["1 whispers forty", "1 whispers not whole"]
    );
}

#[test]
fn what_hangs_on_a_wall_is_on_the_first_square_and_the_floor() {
    let is_met = |check| {
        let stack = [
            says("go"),
            wants(false, Check::Place(check)),
            super::effect(tells("yes")),
        ];
        let mut stage = with_a_window(&stack);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        news(&ear).contains(&"0 whispers yes".to_owned())
    };
    let near = |radius| near(&[WINDOW], Comparison::Equal, radius, Quantifier::All);
    assert!(is_met(near("4")), "the stack is in the fifth column");
    assert!(!is_met(near("3.99")));
    let picks = picked(&[WINDOW, LAMP]);
    let quantifier = Quantifier::All;
    assert!(is_met(PlaceCheck::Level { picks, quantifier }));
    assert!(is_met(PlaceCheck::Seen {
        picks: picked(&[WINDOW]),
        order: Order::Same,
        opacity: 100,
    }));
}

/// A quarter past nine in the evening and seven seconds, on Sunday the fifth of July 2026, by the clocks in Greenwich.
const EVENING: i64 = 1_783_286_107;

/// Whether a stack goes off then, in a room two hours to the east.
fn is_time(timing: Timing) -> bool {
    let rules = WiredRules {
        zone: TimeZone::fixed(Offset::from_hours(2).unwrap()),
        ..WiredRules::default()
    };
    let stack = [
        says("go"),
        wants(false, Check::Timing(timing)),
        toggles(&[LAMP]),
    ];
    let lamp = vec![piece(LAMP, "default", 3, FURNITURE, 0.0)];
    let mut stage = Stage::by(rules, lamp, &[&stack]);
    stage.room = stage.room.with_variables([], EVENING * 1_000);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    news(&ear).iter().any(|line| line.starts_with("1=1"))
}

fn exactly(number: u16) -> Span {
    Span {
        extent: Extent::Exactly,
        from: number,
        to: 0,
    }
}

#[test]
fn what_time_it_is_goes_by_the_clocks_of_the_room_or_of_the_box() {
    assert_eq!(
        Timestamp::from_second(EVENING).unwrap().to_string(),
        "2026-07-05T21:15:07Z"
    );
    let at_hour = |hour, zone| {
        is_time(Timing::Hours(Hours {
            hour: exactly(hour),
            minute: exactly(15),
            second: Span::default(),
            zone,
        }))
    };
    let greenwich = Zone {
        name: "UTC".to_owned(),
        clocks: TimeZone::UTC,
    };
    assert!(at_hour(23, None));
    assert!(!at_hour(21, None));
    assert!(at_hour(21, Some(greenwich)));

    let on_the = |day| {
        is_time(Timing::Days(Days {
            day: exactly(day),
            ..Days::default()
        }))
    };
    assert!(on_the(5));
    assert!(!on_the(6));
}

#[test]
fn a_box_can_wait_for_a_time_between_two_others() {
    let now = i32::try_from(EVENING).unwrap();
    let between = |from, until| is_time(Timing::Dates(DateRange::new(from, until)));
    assert!(between(now - 10, now + 10));
    assert!(between(0, now + 10));
    assert!(!between(now - 10, now - 5));
    assert!(!between(now + 5, now + 10));
    assert!(!between(now - 10, 0), "without an end it never is");
}
