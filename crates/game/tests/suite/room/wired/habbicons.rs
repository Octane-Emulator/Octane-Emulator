//! What boxes make of the habbicons people show, and what they have people show.

use polaris_game::furniture::wired::{
    Deed, Holder, Moments, Operand, Operation, Order, Selector, Setup, Sorts, Sought, Subject,
    Trigger, UserSource, Variable, VariableWatch,
};
use polaris_game::{Command, Gesture, Goal, VisitId};
use polaris_runtime::Room as _;

use super::super::pets;
use super::super::stage::{Ear, at, enter};
use super::bots::robbie;
use super::facts::{becomes, fact, has, is};
use super::{Stage, after, effect, news, says, tells};

const HABBICON: &str = "@habbicon";

fn shown() -> Subject {
    fact(Holder::User, HABBICON)
}

fn gives(number: i32, replaces: bool) -> Setup {
    effect(Deed::Give {
        what: shown(),
        number: Operand {
            number,
            ..Operand::default()
        },
        replaces,
    })
}

fn waits_for(moments: Moments) -> Setup {
    Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(Variable::BuiltIn(HABBICON.to_owned())),
        holder: Holder::User,
        moments,
        ..VariableWatch::default()
    }))
}

/// It is set, and that makes it so.
fn when(it_is: Moments) -> Moments {
    Moments::of(&[(Moments::SET, true), (it_is, true)])
}

/// What there is to hear of habbicons, and of what boxes make of them.
fn heard(ear: &Ear) -> Vec<String> {
    let mut told = news(ear);
    told.retain(|line| line.contains("whispers") || line.contains("shows"));
    told
}

/// Somebody shows a habbicon, and hears what comes of it.
fn shows(stage: &mut Stage, visit: VisitId, habbicon: i32, ear: &Ear) -> Vec<String> {
    stage
        .room
        .apply(Command::Gesture(visit, Gesture::HoldUp(habbicon)));
    heard(ear)
}

fn whispers(stage: &mut Stage, visit: VisitId, text: &str, ear: &Ear) -> Vec<String> {
    stage.say(visit, text);
    heard(ear)
}

#[test]
fn whoever_shows_a_habbicon_has_it_for_as_long_as_clients_show_it() {
    let mut stage = Stage::with(&[
        &[says("any?"), has(shown()), effect(tells("yes"))],
        &[
            says("which?"),
            is(shown(), Order::Same, 61),
            effect(tells("that")),
        ],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.pages.take_goals();
    let nothing: [&str; 0] = [];
    assert_eq!(whispers(&mut stage, visit, "any?", &ear), nothing);

    assert_eq!(shows(&mut stage, visit, 61, &ear), ["0 shows 61"]);
    assert_eq!(stage.pages.take_goals(), [(2, Goal::UseHabbicon)]);
    assert_eq!(
        whispers(&mut stage, visit, "any?", &ear),
        ["0 whispers yes"]
    );
    assert_eq!(
        whispers(&mut stage, visit, "which?", &ear),
        ["0 whispers that"]
    );

    stage.ticks(11, &ear);
    assert_eq!(
        whispers(&mut stage, visit, "any?", &ear),
        ["0 whispers yes"]
    );
    stage.ticks(1, &ear);
    assert_eq!(whispers(&mut stage, visit, "any?", &ear), nothing);
}

#[test]
fn triggers_hear_whether_there_is_another_habbicon() {
    let mut stage = Stage::with(&[
        &[waits_for(when(Moments::RAISED)), effect(tells("more"))],
        &[waits_for(when(Moments::LOWERED)), effect(tells("less"))],
        &[waits_for(when(Moments::SAME)), effect(tells("same"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    for (habbicon, told) in [(61, "more"), (61, "same"), (28, "less")] {
        let told = [format!("0 shows {habbicon}"), format!("0 whispers {told}")];
        assert_eq!(shows(&mut stage, visit, habbicon, &ear), told);
        stage.ticks(2, &ear);
    }
}

#[test]
fn what_has_happened_is_about_the_habbicon_that_is_shown_now() {
    let is_61 = is(fact(Holder::Context, "@event.habbicon"), Order::Same, 61);
    let has_one = has(fact(Holder::Context, "@event.habbicon"));
    let mut stage = Stage::with(&[
        &[waits_for(Moments::ALL), is_61.clone(), effect(tells("61"))],
        &[waits_for(Moments::ALL), has_one, effect(tells("any"))],
        &[says("61?"), is_61, effect(tells("no"))],
        &[says("take"), effect(Deed::Take(shown()))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let told = shows(&mut stage, visit, 61, &ear);
    assert_eq!(told, ["0 shows 61", "0 whispers 61", "0 whispers any"]);
    stage.ticks(2, &ear);
    let told = shows(&mut stage, visit, 28, &ear);
    assert_eq!(told, ["0 shows 28", "0 whispers any"]);
    stage.ticks(2, &ear);
    let nothing: [&str; 0] = [];
    assert_eq!(whispers(&mut stage, visit, "61?", &ear), nothing);
    let told = whispers(&mut stage, visit, "take", &ear);
    assert_eq!(told, ["0 shows 0"], "that is about none");
}

#[test]
fn an_effect_that_waits_still_knows_the_habbicon_it_is_about() {
    let hands_over = |delay| {
        after(
            delay,
            Deed::Change {
                what: fact(Holder::User, "@handitem_id"),
                operation: Operation::Set,
                by: Operand {
                    is_variable: true,
                    what: fact(Holder::Context, "@event.habbicon"),
                    ..Operand::default()
                },
            },
        )
    };
    let held = |delay| {
        let mut stage = Stage::with(&[&[waits_for(Moments::ALL), hands_over(delay)]]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage
            .room
            .apply(Command::Gesture(visit, Gesture::HoldUp(61)));
        let at_once = news(&ear);
        let later = stage.ticks(3, &ear).concat();
        [at_once, later].map(|told| told.contains(&"0 holds 61".to_owned()))
    };
    assert_eq!(held(0), [true, false]);
    assert_eq!(held(2), [false, true]);
}

#[test]
fn boxes_give_habbicons_nobody_has_to_own() {
    let mut stage = Stage::with(&[
        &[says("one"), gives(5, false)],
        &[says("other"), gives(6, true)],
        &[says("too high"), gives(1_000_001, true)],
        &[waits_for(Moments::ALL), effect(tells("changed"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.pages.take_goals();
    let mut told = |word: &str| {
        stage.ticks(2, &ear);
        whispers(&mut stage, visit, word, &ear)
    };
    let nothing: [&str; 0] = [];
    assert_eq!(told("one"), ["0 shows 5", "0 whispers changed"]);
    assert_eq!(told("one"), nothing, "they show one");
    assert_eq!(told("other"), ["0 shows 6", "0 whispers changed"]);
    assert_eq!(told("too high"), nothing);
    assert_eq!(stage.pages.take_goals(), [], "it is no habbicon of theirs");
}

#[test]
fn boxes_change_habbicons_and_take_them() {
    let mut stage = Stage::with(&[
        &[says("seven"), becomes(shown(), 7)],
        &[says("take"), effect(Deed::Take(shown()))],
        &[waits_for(Moments::ALL), effect(tells("changed"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut told = |word: &str| {
        stage.ticks(2, &ear);
        whispers(&mut stage, visit, word, &ear)
    };
    let nothing: [&str; 0] = [];
    assert_eq!(told("take"), nothing, "there is none to take");
    assert_eq!(told("seven"), ["0 shows 7", "0 whispers changed"]);
    assert_eq!(told("take"), ["0 shows 0", "0 whispers changed"]);
    assert_eq!(told("take"), nothing);
}

#[test]
fn bots_show_habbicons_and_pets_do_not() {
    const PETS: i32 = 2;
    const BOTS: i32 = 4;
    let of = |sorts| {
        let everybody = Setup::Selector(Selector {
            narrows: false,
            inverts: false,
            seeks: Sought::Sorts(Sorts::of(sorts)),
        });
        let what = Subject {
            users: UserSource::Selector,
            ..shown()
        };
        let gives = effect(Deed::Give {
            what,
            number: Operand {
                number: 5,
                ..Operand::default()
            },
            replaces: true,
        });
        let mut stage = Stage::with(&[&[says("go"), everybody, gives]]);
        stage.room = stage.room.with_bots(vec![robbie(at(3, 3))]);
        stage.room = stage
            .room
            .with_pets(vec![pets::standing(pets::pet(60, 1), at(1, 3))]);
        let (visit, ear) = enter(&mut stage.room, 2);
        whispers(&mut stage, visit, "go", &ear).len()
    };
    assert_eq!(of(BOTS), 1);
    assert_eq!(of(PETS), 0);
}

#[test]
fn what_an_effect_that_waited_changes_is_heard_before_it_goes_on() {
    let everybody = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Sorts(Sorts::of(1)),
    });
    let gives = |delay| {
        after(
            delay,
            Deed::Give {
                what: Subject {
                    users: UserSource::Selector,
                    ..shown()
                },
                number: Operand {
                    number: 5,
                    ..Operand::default()
                },
                replaces: true,
            },
        )
    };
    let order = |delay| {
        let mut stage = Stage::with(&[
            &[says("go"), everybody.clone(), gives(delay)],
            &[waits_for(Moments::ALL), effect(tells("changed"))],
        ]);
        let (one, ear) = enter(&mut stage.room, 2);
        enter(&mut stage.room, 3);
        heard(&ear);
        stage.say(one, "go");
        let mut told = heard(&ear);
        for line in stage.ticks(2, &ear).concat() {
            if line.contains("whispers") || line.contains("shows") {
                told.push(line);
            }
        }
        told
    };
    assert_eq!(order(0), ["0 shows 5", "1 shows 5", "0 whispers changed"]);
    assert_eq!(order(1), ["0 shows 5", "0 whispers changed", "1 shows 5"]);
}
