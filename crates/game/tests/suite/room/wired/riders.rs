//! Whoever goes along with furniture that wired moves, and what it goes through.

use std::sync::Arc;

use octane_game::furniture::wired::{
    Deed, Extra, FurniSource, Lift, LiftWay, Physics, Reach, Rule, Setup, UserSource,
};
use octane_game::room::pet::Lodging;
use octane_game::{Command, Direction, Position, VisitId};
use octane_runtime::Room as _;

use super::super::pets;
use super::super::stage::{Ear, at, enter, settle, tick};
use super::{FURNITURE, LAMP, Stage, effect, news, picked, piece, says};

/// Something a square wide that lies next to the lamp.
const CRATE: i32 = 3;

/// Moves the lamp some squares.
fn shifts(columns: i8, rows: i8) -> Setup {
    effect(Deed::Shift {
        picks: picked(&[LAMP]),
        columns,
        rows,
    })
}

fn raises_to(hundredths: i32) -> Setup {
    effect(Deed::Raise {
        picks: picked(&[LAMP]),
        lift: Lift::new(LiftWay::To, hundredths),
    })
}

fn carries(users: Reach<UserSource>) -> Setup {
    Setup::Extra(Extra::Carry {
        by_square: false,
        users,
    })
}

/// Everybody of a sort, or everything.
fn all<S>() -> Rule<S> {
    Rule {
        is_ticked: true,
        reach: Reach::Room,
    }
}

/// A room with the lamp in it and somebody on it, who can have the boxes go off.
fn on_the_lamp(rest: &[Setup]) -> (Stage, VisitId, Ear) {
    standing(rest, FURNITURE)
}

/// The same with somebody elsewhere, and a crate two squares behind the lamp.
fn standing(rest: &[Setup], square: Position) -> (Stage, VisitId, Ear) {
    let stack: Vec<Setup> = [says("go")].iter().chain(rest).cloned().collect();
    let things = vec![
        piece(LAMP, "default", 3, FURNITURE, 0.0),
        piece(CRATE, "default", 1, at(2, 2), 0.0),
    ];
    let mut stage = Stage::around(things, &[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, square);
    ear.take();
    (stage, visit, ear)
}

/// Has the boxes go off, and gives back how anything was seen to move.
fn go(stage: &mut Stage, visit: VisitId, ear: &Ear) -> Vec<String> {
    stage.say(visit, "go");
    let mut heard = news(ear);
    heard.retain(|line| line.contains("slides") || line.starts_with("moved"));
    heard
}

#[test]
fn furniture_leaves_people_behind_unless_an_extra_takes_them_along() {
    let (mut stage, visit, ear) = on_the_lamp(&[shifts(1, 0)]);
    assert_eq!(
        go(&mut stage, visit, &ear),
        ["1 slides to 3,1 at 0.0 in 500"]
    );

    let (mut stage, visit, ear) = on_the_lamp(&[shifts(1, 0), carries(Reach::Room)]);
    let told = "1 slides to 3,1 at 0.0 in 500, 0 rides to 3,1 at 0.1 in 500";
    assert_eq!(go(&mut stage, visit, &ear), [told]);

    // They are on it now, and go along again.
    tick(&mut stage.room);
    let told = "1 slides to 4,1 at 0.0 in 500, 0 rides to 4,1 at 0.1 in 500";
    assert_eq!(go(&mut stage, visit, &ear), [told]);
}

#[test]
fn an_extra_takes_along_only_those_it_is_about() {
    let nobody = carries(Reach::From(UserSource::Selector));
    let (mut stage, visit, ear) = on_the_lamp(&[shifts(1, 0), nobody]);
    assert_eq!(
        go(&mut stage, visit, &ear),
        ["1 slides to 3,1 at 0.0 in 500"]
    );
}

#[test]
fn whoever_stands_on_furniture_goes_up_with_it() {
    let (mut stage, visit, ear) = on_the_lamp(&[raises_to(150)]);
    assert_eq!(go(&mut stage, visit, &ear), ["moved 1"]);

    // With an extra that says how long it takes it is seen to rise.
    let slowly = Setup::Extra(Extra::Pace(900));
    let (mut stage, visit, ear) = on_the_lamp(&[raises_to(150), slowly]);
    let told = "1 slides to 2,1 at 1.5 in 900, 0 rides to 2,1 at 1.6 in 900";
    assert_eq!(go(&mut stage, visit, &ear), [told]);
}

#[test]
fn a_pet_goes_up_with_furniture_but_is_not_taken_elsewhere() {
    let with_pet = |rest: &[Setup]| {
        let (Stage { room, pages }, visit, ear) = standing(rest, at(0, 0));
        let pet = Lodging {
            height: 0.1,
            ..pets::standing(pets::pet(50, 1), FURNITURE)
        };
        let room = room.with_pets([pet]);
        (Stage { room, pages }, visit, ear)
    };
    let slowly = Setup::Extra(Extra::Pace(500));
    let (mut stage, visit, ear) = with_pet(&[raises_to(100), slowly]);
    let told = "1 slides to 2,1 at 1.0 in 500, 1 rides to 2,1 at 1.1 in 500";
    assert_eq!(go(&mut stage, visit, &ear), [told]);

    let (mut stage, visit, ear) = with_pet(&[shifts(1, 0), carries(Reach::Room)]);
    assert_eq!(
        go(&mut stage, visit, &ear),
        ["1 slides to 3,1 at 0.0 in 500"]
    );
}

#[test]
fn clients_are_not_told_where_somebody_is_until_they_have_slid_there() {
    let (mut stage, visit, ear) = on_the_lamp(&[shifts(1, 0), carries(Reach::Room)]);
    go(&mut stage, visit, &ear);
    // To turn around would have everybody hear of them.
    let mut hears_of_them = || {
        stage.room.apply(Command::Look(visit, at(0, 1)));
        tick(&mut stage.room);
        ear.take().iter().any(|line| line.contains("0 at 3,1"))
    };
    assert!(!hears_of_them(), "they are still on the way");
    assert!(hears_of_them(), "they have been there for a while");
}

#[test]
fn furniture_goes_through_people_where_an_extra_lets_it() {
    let nothing = Physics::default();
    let after = |physics| {
        let rest = [shifts(1, 0), Setup::Extra(Extra::Physics(physics))];
        let (mut stage, visit, ear) = standing(&rest, at(3, 1));
        go(&mut stage, visit, &ear)
    };
    let expected: [&str; 0] = [];
    assert_eq!(after(nothing), expected, "somebody is in the way");
    let through_people = Physics {
        through_people: all(),
        ..nothing
    };
    assert_eq!(after(through_people), ["1 slides to 3,1 at 0.0 in 500"]);
}

#[test]
fn an_extra_says_what_stops_furniture_and_how_high_it_stays() {
    let after = |physics| {
        let rest = [shifts(0, 1), Setup::Extra(Extra::Physics(physics))];
        let (mut stage, visit, ear) = standing(&rest, at(0, 0));
        go(&mut stage, visit, &ear)
    };
    let nothing = Physics::default();
    assert_eq!(
        after(nothing),
        ["1 slides to 2,2 at 0.1 in 500"],
        "it lies on the crate"
    );
    let level = Physics {
        keeps_height: true,
        ..nothing
    };
    assert_eq!(after(level), ["1 slides to 2,2 at 0.0 in 500"]);
    let stopped = Physics {
        stopped_by: all::<FurniSource>(),
        ..nothing
    };
    let expected: [&str; 0] = [];
    assert_eq!(after(stopped), expected);
}

#[test]
fn furniture_that_would_leave_the_floor_stays_where_it_is() {
    for (columns, rows) in [(0, 0), (3, 0), (-3, 0), (0, -2)] {
        let (mut stage, visit, ear) = standing(&[shifts(columns, rows)], at(0, 0));
        let expected: [&str; 0] = [];
        assert_eq!(go(&mut stage, visit, &ear), expected, "{columns}, {rows}");
        let entered = stage.pages.take_all();
        assert!(entered.is_empty(), "{entered:?}");
    }
}

/// What is heard when the lamp goes a square further from under somebody, being something of this sort.
fn goes_from_under(kind: &str, effect_on: i32, rest: &[Setup]) -> Vec<String> {
    let stack: Vec<Setup> = [says("go"), shifts(1, 0)]
        .iter()
        .chain(rest)
        .cloned()
        .collect();
    let mut lamp = piece(LAMP, kind, 2, FURNITURE, 0.0);
    let definition = Arc::make_mut(&mut lamp.item.definition);
    definition.allows_walking = true;
    definition.service.effect_on_women = effect_on;
    definition.service.effect_on_men = effect_on;
    let mut stage = Stage::around(vec![lamp], &[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, at(1, 1));
    settle(&mut stage.room, visit, FURNITURE);
    tick(&mut stage.room);
    ear.take();
    stage.say(visit, "go");
    news(&ear)
}

#[test]
fn a_plate_that_goes_from_under_somebody_comes_up() {
    let heard = goes_from_under("pressureplate", 0, &[]);
    assert!(heard.contains(&"item 1 is 0".to_owned()), "{heard:?}");
    // Whoever goes along is still on it.
    let heard = goes_from_under("pressureplate", 0, &[carries(Reach::Room)]);
    assert!(!heard.contains(&"item 1 is 0".to_owned()), "{heard:?}");
}

#[test]
fn what_goes_from_under_somebody_takes_its_effect_along() {
    for kind in ["default", "gym_equipment"] {
        let heard = goes_from_under(kind, 29, &[]);
        assert!(heard.contains(&"0 wears 0".to_owned()), "{kind}: {heard:?}");
        let heard = goes_from_under(kind, 29, &[carries(Reach::Room)]);
        assert!(
            !heard.contains(&"0 wears 0".to_owned()),
            "{kind}: {heard:?}"
        );
    }
}

#[test]
fn whoever_goes_along_on_long_equipment_goes_on_working_out() {
    for is_taken_along in [true, false] {
        let rest = is_taken_along.then(|| carries(Reach::Room));
        let stack: Vec<Setup> = [says("go"), shifts(1, 0)].into_iter().chain(rest).collect();
        let mut lamp = piece(LAMP, "gym_equipment", 2, FURNITURE, 0.0);
        // It goes to where half of it was.
        lamp.rotation = Direction::East;
        let definition = Arc::make_mut(&mut lamp.item.definition);
        definition.allows_walking = true;
        definition.length = 2;
        definition.service.effect_on_women = 29;
        definition.service.effect_on_men = 29;
        let mut stage = Stage::around(vec![lamp], &[&stack]);
        let (visit, ear) = enter(&mut stage.room, 2);
        settle(&mut stage.room, visit, at(1, 1));
        settle(&mut stage.room, visit, FURNITURE);
        tick(&mut stage.room);
        ear.take();
        stage.say(visit, "go");
        let heard = news(&ear);
        assert!(heard.concat().contains("1 slides to 3,1"), "{heard:?}");
        let stops = heard.contains(&"0 wears 0".to_owned());
        assert_eq!(stops, !is_taken_along, "{is_taken_along}: {heard:?}");
    }
}
