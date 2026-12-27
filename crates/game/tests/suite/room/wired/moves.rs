//! Furniture that wired moves.

use polaris_game::furniture::wired::{
    Aspects, Course, Deed, Detour, Extra, Family, Form, FurniSource, Heading, Looks, Patrol,
    Quantifier, Setup, Snapshot, Trigger, Turn,
};
use polaris_game::{Command, Direction, Entry, ItemId, VisitId, WiredCommand};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, at, enter, settle, tick};
use super::{CARPET, FURNITURE, LAMP, Stage, effect, news, picked, piece, says, tells};

const EAST: Heading = Heading(5);

fn moves(ids: &[i32], heading: Heading, turn: Turn) -> Setup {
    effect(Deed::Move {
        picks: picked(ids),
        heading,
        turn,
    })
}

/// A piece that goes back and forth, setting out to the east.
fn patrols(hits_people: bool) -> Setup {
    effect(Deed::Patrol(Patrol {
        start: Direction::East,
        detour: Detour::Back,
        hits_people,
        source: FurniSource::Picked,
        courses: vec![Course {
            id: ItemId::new(LAMP),
            way: Direction::East,
            facing: Direction::North,
        }],
    }))
}

/// A room with nothing but a lamp, and somebody in it who can say `go`.
fn with_lamp(rest: Vec<Setup>, others: &[&[Setup]]) -> (Stage, VisitId, Ear) {
    let stack: Vec<Setup> = [says("go")].into_iter().chain(rest).collect();
    let stacks: Vec<&[Setup]> = [&stack[..]]
        .into_iter()
        .chain(others.iter().copied())
        .collect();
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let mut stage = Stage::around(vec![lamp], &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    (stage, visit, ear)
}

/// Says `go`, lets a cycle go by, and gives back how furniture was seen to move.
fn go(stage: &mut Stage, visit: VisitId, ear: &Ear) -> Vec<String> {
    stage.say(visit, "go");
    let mut heard = news(ear);
    heard.extend(stage.ticks(1, ear).concat());
    heard.retain(|line| line.contains("slides") || line.starts_with("moved"));
    heard
}

#[test]
fn furniture_slides_a_square_after_the_boxes_have_lit_up() {
    let rest = vec![moves(&[LAMP], EAST, Turn(0)), effect(tells("there"))];
    let (mut stage, visit, ear) = with_lamp(rest, &[]);
    stage.say(visit, "go");
    assert_eq!(
        news(&ear),
        [
            "10=1 11=1 12=1",
            "1 slides to 3,1 at 0.0 in 500",
            "0 whispers there",
            "0 says go"
        ]
    );
    let entered = stage.pages.take_all();
    assert!(
        matches!(&entered[..], [Entry::Changed(record)] if record.id == ItemId::new(LAMP)),
        "{entered:?}"
    );

    // The same box moves it once in a cycle, however often it goes off.
    stage.say(visit, "go");
    assert_eq!(news(&ear), ["0 whispers there", "0 says go"]);
    tick(&mut stage.room);
    assert_eq!(
        go(&mut stage, visit, &ear),
        ["1 slides to 4,1 at 0.0 in 500"]
    );
    assert_eq!(go(&mut stage, visit, &ear), [""; 0], "the room ends there");
}

#[test]
fn extras_say_how_furniture_gets_there() {
    let slowly = vec![
        moves(&[LAMP], EAST, Turn(0)),
        Setup::Extra(Extra::Pace(1_500)),
    ];
    let (mut stage, visit, ear) = with_lamp(slowly, &[]);
    let told = ["1 slides to 3,1 at 0.0 in 1500"];
    assert_eq!(go(&mut stage, visit, &ear), told);

    let at_once = vec![moves(&[LAMP], EAST, Turn(0)), Setup::Extra(Extra::Still)];
    let (mut stage, visit, ear) = with_lamp(at_once, &[]);
    assert_eq!(go(&mut stage, visit, &ear), ["moved 1"]);

    // What turns is put down where it goes, unless an extra has it slide.
    let turning = vec![moves(&[LAMP], EAST, Turn(1))];
    let (mut stage, visit, ear) = with_lamp(turning, &[]);
    assert_eq!(go(&mut stage, visit, &ear), ["moved 1"]);
}

#[test]
fn furniture_goes_back_to_how_it_was() {
    let looks = Looks {
        id: ItemId::new(LAMP),
        state: "2".to_owned(),
        rotation: 4,
        square: (0, 2),
        z: 0.5,
        wall: None,
    };
    let restores = |aspects| {
        effect(Deed::Restore(Snapshot {
            aspects,
            source: FurniSource::Picked,
            quantifier: Quantifier::All,
            looks: vec![looks.clone()],
        }))
    };
    let after = |aspects| {
        let (mut stage, visit, _) = with_lamp(vec![restores(aspects)], &[]);
        stage.say(visit, "go");
        let entered = stage.pages.take_all();
        let Some(Entry::Changed(record)) = entered.last() else {
            return "as it was".to_owned();
        };
        format!("{} at {:?}", record.state, record.spot)
    };

    let nothing = Aspects::default();
    assert_eq!(after(nothing), "as it was");
    let state = after(Aspects {
        state: true,
        ..nothing
    });
    assert!(
        state.starts_with("2 at ") && state.contains("x: 2, y: 1"),
        "{state}"
    );
    let spot = after(Aspects {
        position: true,
        ..nothing
    });
    assert!(
        spot.starts_with("0 at ") && spot.contains("x: 0, y: 2"),
        "{spot}"
    );
    assert!(
        spot.contains("North, z: 0.0"),
        "no more than was asked: {spot}"
    );
    let everything = after(Aspects {
        state: true,
        rotation: true,
        position: true,
        altitude: true,
    });
    assert!(everything.starts_with("2 at "), "{everything}");
    assert!(everything.contains("South, z: 0.5"), "{everything}");
}

#[test]
fn furniture_that_runs_into_somebody_sets_off_what_waits_for_that() {
    let bumped = [
        Setup::Trigger(Trigger::Collides),
        effect(tells("bumped into %user%")),
    ];
    let (mut stage, visit, ear) = with_lamp(vec![effect(Deed::Chase(picked(&[LAMP])))], &[&bumped]);
    settle(&mut stage.room, visit, at(4, 1));
    ear.take();

    // It sees them two squares away, and comes to stand before them.
    assert_eq!(
        go(&mut stage, visit, &ear),
        ["1 slides to 3,1 at 0.0 in 500"]
    );
    stage.say(visit, "go");
    let heard = news(&ear);
    assert!(
        heard.contains(&"0 whispers bumped into user 2".to_owned()),
        "{heard:?}"
    );
}

#[test]
fn furniture_runs_from_whoever_is_nearest() {
    let (mut stage, visit, ear) = with_lamp(vec![effect(Deed::Flee(picked(&[LAMP])))], &[]);
    settle(&mut stage.room, visit, at(0, 1));
    ear.take();
    let told = ["1 slides to 3,1 at 0.0 in 500"];
    assert_eq!(go(&mut stage, visit, &ear), told);
}

#[test]
fn furniture_turns_back_where_it_cannot_go_on() {
    let (mut stage, visit, ear) = with_lamp(vec![patrols(false)], &[]);
    settle(&mut stage.room, visit, at(0, 0));
    ear.take();
    let mut squares = Vec::new();
    for _ in 0..6 {
        squares.extend(go(&mut stage, visit, &ear));
    }
    let expected = [3, 4, 3, 2, 1, 0].map(|x| format!("1 slides to {x},1 at 0.0 in 500"));
    assert_eq!(squares, expected);
}

#[test]
fn furniture_turns_before_people_unless_it_is_to_run_into_them() {
    for (hits_people, expected) in [
        (false, vec!["1 slides to 1,1 at 0.0 in 500"]),
        (true, Vec::new()),
    ] {
        let (mut stage, visit, ear) = with_lamp(vec![patrols(hits_people)], &[]);
        settle(&mut stage.room, visit, at(3, 1));
        ear.take();
        assert_eq!(go(&mut stage, visit, &ear), expected, "{hits_people}");
    }
}

#[test]
fn what_set_a_trigger_off_is_put_beside_other_furniture() {
    let clicked = Setup::Trigger(Trigger::Clicks(picked(&[CARPET])));
    let joins = effect(Deed::Join {
        picks: picked(&[LAMP]),
        side: 2,
        gap: 0,
    });
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let carpet = piece(CARPET, "default", 1, at(0, 2), 0.0);
    let mut stage = Stage::around(vec![lamp, carpet], &[&[clicked, joins]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.room.apply(Command::Click(visit, ItemId::new(CARPET)));
    assert_eq!(news(&ear), ["10=1 11=1", "2 slides to 3,1 at 0.0 in 500"]);
}

#[test]
fn a_box_that_is_set_anew_sends_furniture_out_anew() {
    let (mut stage, visit, ear) = with_lamp(vec![patrols(false)], &[]);
    settle(&mut stage.room, visit, at(0, 0));
    let (owner, _) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    ear.take();
    let squares: Vec<String> = (0..3).flat_map(|_| go(&mut stage, visit, &ear)).collect();
    assert!(
        squares[2].contains("to 3,1"),
        "it is on its way back: {squares:?}"
    );

    let form = Form {
        numbers: vec![2, 5, 0],
        picks: vec![LAMP],
        furni_sources: vec![100],
        ..Form::default()
    };
    let effect = ItemId::new(11);
    stage
        .room
        .apply(WiredCommand::SetBox(owner, effect, Family::Effect, Some(Box::new(form))).into());
    let told = ["1 slides to 4,1 at 0.0 in 500"];
    assert_eq!(go(&mut stage, visit, &ear), told);
}
