//! Stacks that have others go off through antennas.

use polaris_game::furniture::wired::{
    Aspects, Beat, Check, Deed, FurniSource, Holder, Listening, Looks, Message, Moments,
    Quantifier, Selector, Setup, Signal, Snapshot, Sorts, Sought, Trigger, UserSource, Variable,
    VariableWatch,
};
use polaris_game::{Command, Gesture, ItemId, VisitId};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, at, enter};
use super::facts::{becomes, fact};
use super::{FURNITURE, LAMP, Stage, effect, news, picked, piece, says, tells, toggles, wants};

/// Another lamp.
const OTHER: i32 = 3;

/// The antennas.
const NORTH: i32 = 5;
const SOUTH: i32 = 6;
const EAST: i32 = 7;

/// Sends the usual signal to some antennas.
fn sends(antennas: &[i32]) -> Setup {
    effect(Deed::Signal {
        signal: signal(antennas),
        is_negative: false,
    })
}

fn signal(antennas: &[i32]) -> Signal {
    Signal {
        antennas: picked(antennas),
        ..Signal::default()
    }
}

fn hears(antenna: i32) -> Setup {
    Setup::Trigger(Trigger::Signalled(Listening {
        antennas: picked(&[antenna]),
        channel: antenna,
    }))
}

/// A room with both lamps and the antennas.
fn stage(stacks: &[&[Setup]]) -> Stage {
    let things = vec![
        piece(LAMP, "default", 3, FURNITURE, 0.0),
        piece(OTHER, "default", 3, at(2, 2), 0.0),
        piece(NORTH, "antenna", 2, at(1, 3), 0.0),
        piece(SOUTH, "antenna", 2, at(2, 3), 0.0),
        piece(EAST, "antenna", 2, at(3, 3), 0.0),
    ];
    Stage::around(things, stacks)
}

/// What is told to people when somebody says `go`, in this order.
fn told(stage: &mut Stage, visit: VisitId, ear: &Ear) -> Vec<String> {
    stage.say(visit, "go");
    let mut heard = news(ear);
    heard.retain(|line| line.contains("whispers"));
    heard
}

#[test]
fn a_signal_has_what_listens_go_off() {
    let mut stage = stage(&[
        &[says("go"), sends(&[NORTH])],
        &[hears(NORTH), toggles(&[LAMP]), effect(tells("heard"))],
        &[hears(SOUTH), effect(tells("never"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    // The antenna shows that something has gone through it.
    let sent = "5=1 10=1 11=1";
    let received = "1=1 20=1 21=1 22=1";
    // What comes of a signal follows the line that had it sent.
    assert_eq!(
        news(&ear),
        [sent, "0 says go", received, "0 whispers heard"]
    );
    stage.ticks(1, &ear);
    stage.say(visit, "go");
    assert!(news(&ear)[0].contains("5=0"));
}

#[test]
fn a_signal_is_heard_after_all_else_that_a_stack_has_brought_about() {
    let varies = |name: &str| {
        Setup::Trigger(Trigger::Varied(VariableWatch {
            variable: Some(Variable::BuiltIn(name.to_owned())),
            holder: Holder::User,
            moments: Moments::ALL,
            ..VariableWatch::default()
        }))
    };
    let mut stage = stage(&[
        &[
            varies("@habbicon"),
            sends(&[NORTH]),
            becomes(fact(Holder::User, "@handitem_id"), 5),
        ],
        &[hears(NORTH), effect(tells("signal"))],
        &[varies("@handitem_id"), effect(tells("held"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage
        .room
        .apply(Command::Gesture(visit, Gesture::HoldUp(61)));
    let mut told = news(&ear);
    told.retain(|line| line.contains("whispers"));
    assert_eq!(told, ["0 whispers held", "0 whispers signal"]);
}

#[test]
fn whoever_has_rights_signals_by_touching_an_antenna() {
    let mut stage = stage(&[&[hears(NORTH), effect(tells("heard"))]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let touch = |visit| Command::Use(visit, ItemId::new(NORTH));
    stage.room.apply(touch(visit));
    assert_eq!(news(&ear), Vec::<String>::new());

    let (owner, ear) = stage.enter_owner();
    stage.room.apply(touch(owner));
    let told = ["item 5 is 1", "10=1 11=1", "1 whispers heard"];
    assert_eq!(news(&ear), told);
}

#[test]
fn there_can_be_a_signal_for_each_of_the_people() {
    let everybody = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Sorts(Sorts::of(1)),
    });
    let sends = |for_each_person| {
        effect(Deed::Signal {
            signal: Signal {
                users: UserSource::Selector,
                for_each_person,
                ..signal(&[NORTH])
            },
            is_negative: false,
        })
    };
    let to = |users| {
        effect(Deed::Say {
            message: Message {
                text: "you".to_owned(),
                users,
                ..Message::default()
            },
            is_negative: false,
        })
    };
    let heard = |for_each_person, users| {
        let mut stage = stage(&[
            &[says("go"), everybody.clone(), sends(for_each_person)],
            &[hears(NORTH), to(users)],
        ]);
        let (visit, one) = enter(&mut stage.room, 2);
        let (_, other) = enter(&mut stage.room, 3);
        one.take();
        let one = told(&mut stage, visit, &one).len();
        let other = news(&other);
        let other = other.iter().filter(|line| line.contains("whispers"));
        [one, other.count()]
    };
    // One signal is about whoever had it sent, and takes everybody along.
    assert_eq!(heard(false, UserSource::Trigger), [1, 0]);
    assert_eq!(heard(false, UserSource::Signal), [1, 1]);
    // An effect does something once at a time, so only whoever comes first is told.
    assert_eq!(heard(true, UserSource::Trigger).iter().sum::<usize>(), 1);
}

#[test]
fn two_stacks_that_signal_each_other_come_to_an_end() {
    let mut stage = stage(&[
        &[hears(NORTH), sends(&[SOUTH])],
        &[hears(SOUTH), sends(&[NORTH])],
        &[says("go"), sends(&[NORTH])],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let there = "6=1 10=1 11=1";
    let and_back = "5=0 20=1 21=1";
    assert_eq!(news(&ear), ["5=1 30=1 31=1", "0 says go", there, and_back]);
}

#[test]
fn all_that_comes_of_a_signal_comes_before_the_next_one() {
    let mut stage = stage(&[
        &[says("go"), sends(&[NORTH]), sends(&[SOUTH])],
        &[hears(NORTH), effect(tells("first")), sends(&[EAST])],
        &[hears(SOUTH), effect(tells("last"))],
        &[hears(EAST), effect(tells("second"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let told = told(&mut stage, visit, &ear);
    assert_eq!(
        told,
        ["0 whispers first", "0 whispers second", "0 whispers last"]
    );
}

#[test]
fn a_signal_that_time_has_sent_arrives_at_once() {
    let is_dark = Check::Matches(Snapshot {
        aspects: Aspects {
            state: true,
            ..Aspects::default()
        },
        source: FurniSource::Picked,
        quantifier: Quantifier::All,
        looks: vec![Looks {
            id: ItemId::new(LAMP),
            state: "0".to_owned(),
            rotation: 0,
            square: (2, 1),
            z: 0.0,
            wall: None,
        }],
    });
    let once = Setup::Trigger(Trigger::At(Beat::Normal, 500));
    let heard = |trigger: Setup| {
        let mut stage = stage(&[
            &[trigger, sends(&[NORTH]), toggles(&[LAMP])],
            &[
                hears(NORTH),
                wants(false, is_dark.clone()),
                toggles(&[OTHER]),
            ],
        ]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        let mut told = news(&ear);
        told.extend(stage.ticks(1, &ear).concat());
        told.concat().contains("3=1")
    };
    // Whether the lamp is lit already says which came first.
    assert!(heard(once));
    assert!(!heard(says("go")));
}
