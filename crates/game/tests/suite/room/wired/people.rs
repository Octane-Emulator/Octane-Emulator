//! What wired does with people: pushing, holding and seating them, and taking them and furniture to each other.

use std::sync::Arc;

use octane_game::furniture::wired::{
    Being, Bidding, Check, Curve, Deed, Extra, Freeze, Picks, Push, Quantifier, Resume, Setup,
    Shape, Spin, Trigger, UserSource,
};
use octane_game::{Command, Direction, Position, Rests, Understanding, VisitId, WiredRules};
use octane_runtime::Room as _;

use super::super::stage::{Ear, at, enter, settle, tick};
use super::{FURNITURE, LAMP, Stage, effect, news, picked, piece, says, tells, wants};

/// A piece two squares wide, of a sort that is walked onto anew at each step over it.
const PIT: i32 = 4;

const USERS: UserSource = UserSource::Trigger;

pub(super) fn pushes(way: Direction, spin: Option<Spin>) -> Setup {
    let push = Push {
        way: Some(way),
        spin,
    };
    effect(Deed::Push { users: USERS, push })
}

fn pushes_far(way: Direction, squares: u8) -> Setup {
    let push = Push {
        way: Some(way),
        spin: None,
    };
    effect(Deed::PushFar {
        users: USERS,
        push,
        squares,
    })
}

fn brings_the_lamp() -> Setup {
    effect(Deed::Bring {
        picks: picked(&[LAMP]),
        users: USERS,
    })
}

fn puts_on_the_lamp(resume: Resume) -> Setup {
    effect(Deed::PutOn {
        picks: picked(&[LAMP]),
        users: USERS,
        resume,
    })
}

pub(super) fn freezes(ends_elsewhere: bool) -> Setup {
    let freeze = Freeze {
        ends_elsewhere,
        ..Freeze::default()
    };
    effect(Deed::Freeze {
        users: USERS,
        freeze,
    })
}

fn takes_to_the_lamp() -> Setup {
    effect(Deed::WalkTo {
        picks: picked(&[LAMP]),
        users: USERS,
        is_at_once: true,
    })
}

pub(super) fn bids(what: Bidding, message: &str) -> Setup {
    effect(Deed::Bid {
        what,
        users: USERS,
        message: message.to_owned(),
    })
}

/// A room with the lamp in it, and somebody on a square who can have the boxes go off by saying `go` for the
/// first of the stacks, and `on` for the second.
fn standing(square: Position, first: &[Setup], second: &[Setup]) -> (Stage, VisitId, Ear) {
    let first: Vec<Setup> = [says("go")].iter().chain(first).cloned().collect();
    let second: Vec<Setup> = [says("on")].iter().chain(second).cloned().collect();
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let mut stage = Stage::around(vec![lamp], &[&first, &second]);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, square);
    ear.take();
    (stage, visit, ear)
}

/// What is heard of anything that moves, of what somebody wears, and of what is whispered.
fn seen(ear: &Ear) -> Vec<String> {
    let mut heard = news(ear);
    heard.retain(|line| {
        ["slides", "rides", "turns", "wears", "whispers"]
            .iter()
            .any(|word| line.contains(word))
    });
    heard
}

/// Where somebody is seen to be, each time it is told.
fn places(ear: &Ear) -> Vec<String> {
    let mut heard = ear.take();
    heard.retain(|line| line.contains(" facing "));
    heard
}

/// Lets a cycle go by, and gives back where somebody is seen to be in it.
fn cycle(stage: &mut Stage, ear: &Ear) -> Vec<String> {
    tick(&mut stage.room);
    places(ear)
}

fn say(stage: &mut Stage, visit: VisitId, word: &str, ear: &Ear) -> Vec<String> {
    stage.say(visit, word);
    seen(ear)
}

#[test]
fn a_push_has_somebody_slide_to_the_next_square() {
    let (mut stage, visit, ear) = standing(at(1, 1), &[pushes(Direction::East, None)], &[]);
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["0 rides to 2,1 at 0.1 in 500"]);

    // Clients would have them jump there if they heard of it before they have slid all the way.
    let told: Vec<_> = (0..3).map(|_| cycle(&mut stage, &ear)).collect();
    let there = vec!["0 at 2,1 facing 2 /".to_owned()];
    assert_eq!(told, [vec![], there, vec![]]);
}

#[test]
fn an_effect_that_rests_may_go_off_for_somebody_else() {
    for rests in [Rests::ForAll, Rests::ForEach] {
        let rules = WiredRules {
            rests,
            ..WiredRules::default()
        };
        let stack = [says("go"), pushes(Direction::East, None)];
        let mut stage = Stage::by(rules, Vec::new(), &[&stack]);
        let (one, ear) = enter(&mut stage.room, 2);
        settle(&mut stage.room, one, at(1, 1));
        let (two, _) = enter(&mut stage.room, 3);
        settle(&mut stage.room, two, at(1, 2));
        ear.take();
        let mut slides = |visit| {
            let heard = say(&mut stage, visit, "go", &ear);
            heard.iter().any(|line| line.contains("rides"))
        };
        assert!(slides(one));
        assert!(!slides(one), "it rests");
        assert_eq!(slides(two), rests == Rests::ForEach);
        assert!(!slides(two), "it rests for them as well");
    }
}

#[test]
fn only_the_first_curve_of_a_stack_has_people_jump() {
    let curve = |shape| {
        Setup::Extra(Extra::Curve(Curve {
            shape,
            ..Curve::default()
        }))
    };
    let [straight, jump] = [Shape::Straight, Shape::Jump].map(curve);
    let push = pushes(Direction::East, None);
    for (extras, jumps) in [([&jump, &straight], true), ([&straight, &jump], false)] {
        let stack = [push.clone(), extras[0].clone(), extras[1].clone()];
        let (mut stage, visit, ear) = standing(at(1, 1), &stack, &[]);
        let understands = Understanding {
            jumps: true,
            ..Understanding::default()
        };
        stage.room.apply(Command::Understand(visit, understands));
        news(&ear);
        stage.say(visit, "go");
        let heard = news(&ear);
        let is_told = heard.iter().any(|line| line.contains(" go along curve "));
        assert_eq!(is_told, jumps, "{heard:?}");
    }
}

#[test]
fn a_push_off_the_floor_or_into_somebody_only_turns() {
    let turn = Some(Spin::Right);
    let (mut stage, visit, ear) = standing(at(0, 0), &[pushes(Direction::North, turn)], &[]);
    // They came down the column of the door, and faced away from it.
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["0 turns to 1"]);

    let (mut stage, visit, ear) = standing(at(2, 1), &[pushes(Direction::West, turn)], &[]);
    let (other, _) = enter(&mut stage.room, 3);
    settle(&mut stage.room, other, at(1, 1));
    ear.take();
    assert_eq!(say(&mut stage, visit, "go", &ear), ["0 turns to 3"]);
}

#[test]
fn a_long_push_goes_on_until_something_is_in_the_way() {
    let far = pushes_far(Direction::South, 10);
    let (mut stage, visit, ear) = standing(at(1, 0), &[far], &[]);
    let told = say(&mut stage, visit, "go", &ear);
    let squares = [
        "0 rides to 1,1 at 0.0 in 500",
        "0 rides to 1,2 at 0.0 in 500",
    ];
    assert_eq!(told, squares);
    assert_eq!(say(&mut stage, visit, "go", &ear), [""; 0]);
}

#[test]
fn a_push_without_animation_is_over_at_once() {
    let still = Setup::Extra(Extra::Still);
    let first = [pushes(Direction::East, None), still];
    let (mut stage, visit, ear) = standing(at(1, 1), &first, &[]);
    stage.say(visit, "go");
    assert_eq!(
        places(&ear),
        ["0 at 1,1 facing 2 /", "0 at 2,1 facing 2 /"],
        "the first is of clearing up whatever they did, and the second is of the push"
    );
    // The click that had them go is not taken for one on the floor.
    stage.room.apply(Command::Walk(visit, at(1, 2)));
    let walks = |told: Vec<String>| told.iter().any(|line| line.contains("/mv"));
    assert!(!walks(cycle(&mut stage, &ear)));
    stage.room.apply(Command::Walk(visit, at(1, 2)));
    assert!(walks(cycle(&mut stage, &ear)));
}

#[test]
fn whoever_is_put_on_furniture_may_walk_on_from_there() {
    let after = |resume| {
        let first = [puts_on_the_lamp(resume)];
        let (mut stage, visit, ear) = standing(at(0, 2), &first, &[]);
        stage.room.apply(Command::Walk(visit, at(3, 1)));
        cycle(&mut stage, &ear);
        let told = say(&mut stage, visit, "go", &ear);
        assert_eq!(told, ["0 rides to 2,1 at 0.1 in 500"]);
        let told = (0..5).flat_map(|_| cycle(&mut stage, &ear));
        let last = told.last().unwrap();
        last.split(" facing ").next().unwrap().to_owned()
    };
    assert_eq!(after(Resume::Never), "0 at 2,1");
    assert_eq!(after(Resume::Always), "0 at 3,1");
    assert_eq!(
        after(Resume::IfNearer),
        "0 at 3,1",
        "the lamp is on their way"
    );
}

#[test]
fn furniture_comes_to_somebody_and_goes_along_as_they_walk() {
    let (mut stage, visit, ear) = standing(at(0, 0), &[brings_the_lamp()], &[]);
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["1 slides to 0,0 at 0.0 in 500"]);

    stage.ticks(1, &ear);
    stage.room.apply(Command::Walk(visit, at(3, 0)));
    stage.ticks(1, &ear);
    let told = say(&mut stage, visit, "go", &ear);
    assert_eq!(told, ["1 slides to 1,0 at 0.0 in 500"]);
    // From here on it needs no more telling, until they stop.
    let told: Vec<_> = (0..4)
        .map(|_| {
            stage
                .ticks(1, &ear)
                .concat()
                .into_iter()
                .filter(|line| line.contains("slides"))
                .collect::<Vec<_>>()
        })
        .collect();
    let slides = |to: &str| vec![format!("1 slides to {to} at 0.0 in 500")];
    assert_eq!(told, [slides("2,0"), slides("3,0"), vec![], vec![]]);
}

#[test]
fn whoever_is_frozen_goes_nowhere_until_they_are_let_go() {
    let thaws = effect(Deed::Thaw(USERS));
    let (mut stage, visit, ear) = standing(at(1, 0), &[freezes(false)], &[thaws]);
    assert_eq!(say(&mut stage, visit, "go", &ear), ["0 wears 218"]);
    stage.room.apply(Command::Walk(visit, at(3, 0)));
    assert_eq!(cycle(&mut stage, &ear), [""; 0]);

    stage.say(visit, "on");
    assert_eq!(seen(&ear), [""; 0], "it takes until the next cycle");
    assert!(stage.ticks(1, &ear).concat().contains(&"0 wears 0".into()));
    stage.room.apply(Command::Walk(visit, at(3, 0)));
    let told = cycle(&mut stage, &ear);
    assert_eq!(told, ["0 at 1,0 facing 2 /mv 2,0,0.0/"]);
}

#[test]
fn being_taken_elsewhere_ends_a_freeze_that_says_so() {
    let is_free = |ends_elsewhere| {
        let first = [freezes(ends_elsewhere)];
        let (mut stage, visit, ear) = standing(at(1, 0), &first, &[takes_to_the_lamp()]);
        stage.say(visit, "go");
        stage.say(visit, "on");
        stage.ticks(4, &ear);
        stage.room.apply(Command::Walk(visit, at(1, 2)));
        let told = cycle(&mut stage, &ear);
        told.iter()
            .any(|line| line.contains("0 at 2,1") && line.contains("/mv"))
    };
    assert!(is_free(true));
    assert!(!is_free(false));
}

#[test]
fn whoever_is_taken_somewhere_at_once_walks_onto_it_when_they_get_there() {
    let on = Setup::Trigger(Trigger::WalksOn(picked(&[LAMP])));
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let stacks: [&[Setup]; 2] = [
        &[says("go"), takes_to_the_lamp()],
        &[on, effect(tells("on"))],
    ];
    let mut stage = Stage::around(vec![lamp], &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, at(1, 0));
    ear.take();

    assert_eq!(say(&mut stage, visit, "go", &ear), ["0 wears 235"]);
    let told: Vec<_> = (0..4)
        .map(|_| {
            tick(&mut stage.room);
            seen(&ear)
        })
        .collect();
    let told: Vec<_> = told.iter().map(|cycle| cycle.concat()).collect();
    assert_eq!(told, ["", "0 whispers on", "0 wears 0", ""]);
}

#[test]
fn people_sit_and_lie_down_when_they_are_told_to() {
    let sits = bids(Bidding::Sit, "sit, %user%");
    let lies = bids(Bidding::LieDown, "lie");
    let (mut stage, visit, ear) = standing(at(1, 1), &[sits], &[lies]);
    stage.say(visit, "go");
    let heard = ear.take();
    assert!(
        heard.contains(&"0 at 1,1 facing 2 /sit 0.55 1/".into()),
        "{heard:?}"
    );
    assert!(
        heard.contains(&"0 whispers sit, user 2".into()),
        "{heard:?}"
    );

    stage.say(visit, "on");
    let heard = ear.take();
    let lies = "0 at 1,1 facing 2 /sit 0.55 1/lay 0.5/";
    assert!(
        heard.contains(&lies.into()),
        "they still sit as well: {heard:?}"
    );
    assert!(heard.contains(&"0 whispers lie".into()), "{heard:?}");
}

#[test]
fn whoever_is_told_to_hurry_takes_two_squares_at_a_time() {
    let (mut stage, visit, ear) = standing(at(0, 0), &[bids(Bidding::Hurry, "")], &[]);
    let first_step = |stage: &mut Stage, to| {
        stage.room.apply(Command::Walk(visit, to));
        cycle(stage, &ear).concat()
    };
    assert_eq!(
        first_step(&mut stage, at(3, 0)),
        "0 at 0,0 facing 2 /mv 1,0,0.0/"
    );
    stage.ticks(4, &ear);
    stage.say(visit, "go");
    ear.take();
    assert_eq!(
        first_step(&mut stage, at(0, 0)),
        "0 at 3,0 facing 6 /mv 1,0,0.0/"
    );
}

#[test]
fn a_condition_asks_how_people_are() {
    let after = |are, first: &[Setup]| {
        let asks = wants(
            false,
            Check::People {
                are,
                users: USERS,
                quantifier: Quantifier::All,
            },
        );
        let (mut stage, visit, ear) = standing(at(1, 1), first, &[asks, effect(tells("so"))]);
        stage.say(visit, "go");
        stage.say(visit, "on");
        seen(&ear).contains(&"0 whispers so".to_owned())
    };
    let east = 1 << Direction::East.rotation();
    assert!(after(Being::Facing(east), &[]));
    assert!(!after(Being::Facing(!east), &[]));
    assert!(after(Being::Frozen(0), &[freezes(false)]));
    assert!(!after(Being::Frozen(0), &[]));
    let glow = Freeze::default().glow;
    assert!(after(Being::Wearing(glow), &[freezes(false)]));
    assert!(!after(Being::Wearing(glow + 1), &[freezes(false)]));
    assert!(!after(Being::Holding(0), &[]));
}

#[test]
fn some_furniture_is_walked_onto_anew_at_each_step_over_it() {
    let steps = |kind, trigger: fn(Picks) -> Trigger| {
        let mut pit = piece(PIT, kind, 1, at(1, 1), 0.0);
        Arc::make_mut(&mut pit.item.definition).width = 2;
        pit.item.state = "1".to_owned();
        let on = Setup::Trigger(trigger(picked(&[PIT])));
        let mut stage = Stage::around(vec![pit], &[&[on, effect(tells("on"))]]);
        let (visit, ear) = enter(&mut stage.room, 2);
        settle(&mut stage.room, visit, at(3, 1));
        let heard = ear.take();
        heard.iter().filter(|line| *line == "0 whispers on").count()
    };
    assert_eq!(steps("default", Trigger::WalksOn), 1);
    assert_eq!(steps("gate", Trigger::WalksOn), 2, "a gate that is open");
    assert_eq!(steps("default", Trigger::StepsOn), 2, "each step");
    assert_eq!(steps("gate", Trigger::StepsOn), 2, "and no step twice");
}
