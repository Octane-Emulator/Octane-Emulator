//! A room that is filled to see how much it, and the clients, can carry.

use std::sync::Arc;

use polaris_game::furniture::Owner;
use polaris_game::{
    Command, Definition, Entry, Fitting, ItemId, LoadCommand, LoadFigures, LoadPhase, LoadTally,
    Rights, RollerRules, Room, Scenario, Settings, Stress, VisitId,
};
use polaris_runtime::{Next, Room as _};

use super::building::{enter, item};
use super::stage::{Ear, Pages, room_with_ledger, tick};

fn owner() -> Owner {
    Owner {
        id: 1,
        name: "user 1".into(),
    }
}

fn settings() -> Settings {
    Settings {
        owner: owner(),
        // They would stand still.
        rollers: RollerRules {
            speed: -1,
            carries: 1,
        },
        ..Settings::default()
    }
}

fn load(room: &mut Room<Ear>, command: LoadCommand) {
    room.apply(Command::Load(command));
}

fn ticks(room: &mut Room<Ear>, count: u32) {
    for _ in 0..count {
        tick(room);
    }
}

fn heard<'a>(told: &'a [String], what: &str) -> Vec<&'a String> {
    told.iter().filter(|line| line.contains(what)).collect()
}

#[test]
fn a_crowd_walks_in_ten_at_a_time_and_talks() {
    let (mut room, pages) = room_with_ledger(settings());
    let (visit, ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    load(&mut room, LoadCommand::Gather(owner(), 25));

    tick(&mut room);
    let told = ear.take();
    let came = heard(&told, "bots: 1, first Test");
    // Three groups, a quarter of a second apart: the last comes with the cycle after this one at the latest.
    assert!(came.len() >= 20, "{told:?}");
    assert!(came[0].ends_with("first Test1: Load test"), "{told:?}");
    ticks(&mut room, 11);
    let told = ear.take();
    let test_lines = told.iter().filter(|line| line.contains(" says "));
    assert!(test_lines.count() >= 25, "{told:?}");

    load(
        &mut room,
        LoadCommand::Disperse(visit, "%amount% gone".to_owned()),
    );
    let told = ear.take();
    assert_eq!(heard(&told, "removed").len(), 25);
    assert_eq!(heard(&told, "25 gone").len(), 1, "{told:?}");
    ticks(&mut room, 12);
    assert_eq!(heard(&ear.take(), " says "), [""; 0]);
    let entries = pages.take_all();
    assert!(
        !entries.iter().any(|e| matches!(e, Entry::Bot(_))),
        "{entries:?}"
    );
}

#[test]
fn a_second_crowd_takes_the_numbers_that_are_free() {
    let (mut room, _pages) = room_with_ledger(settings());
    let (_, ear) = enter(&mut room, 1, Rights::Owner);
    load(&mut room, LoadCommand::Gather(owner(), 15));
    load(&mut room, LoadCommand::Gather(owner(), 15));
    ticks(&mut room, 3);
    let told = ear.take();
    let mut names = heard(&told, "bots: 1, first Test");
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 30);
}

fn piece(kind: &str) -> Arc<Definition> {
    item(kind, ItemId::new(1), "0").definition
}

fn fitting() -> Fitting {
    Fitting {
        item: Ok(piece("default")),
        roller: Ok(piece("roller")),
        trigger: Ok(piece("wf_trg_game_starts")),
        effect: Ok(piece("wf_act_log")),
        tag: "0123abcd".to_owned(),
    }
}

const SCENARIO: Scenario = Scenario {
    room: 1,
    bots: 4,
    items: 6,
    rollers: 2,
    stacks: 3,
    events: 20,
    item: 0,
    lines: 10,
    seconds: 5,
    seed: 42,
    movement: false,
};

fn fill(room: &mut Room<Ear>, scenario: Scenario, fitting: Fitting) -> Arc<LoadTally> {
    let tally = Arc::new(LoadTally::default());
    let stress = Stress {
        scenario,
        fitting,
        tally: Arc::clone(&tally),
    };
    load(room, LoadCommand::Fill(Box::new(stress)));
    tally
}

fn counts(figures: &LoadFigures) -> [u32; 4] {
    [figures.bots, figures.items, figures.rollers, figures.stacks]
}

fn filled(scenario: Scenario) -> (Room<Ear>, Pages, Ear, Arc<LoadTally>) {
    let (mut room, pages) = room_with_ledger(settings());
    let (_, ear) = enter(&mut room, 1, Rights::Owner);
    pages.take_all();
    ear.take();
    let tally = fill(&mut room, scenario, fitting());
    (room, pages, ear, tally)
}

#[test]
fn a_program_fills_a_room_for_a_while() {
    let (mut room, pages, ear, tally) = filled(SCENARIO);
    let figures = tally.figures();
    assert_eq!(figures.phase, LoadPhase::Active);
    assert_eq!(counts(&figures), [4, 6, 2, 3]);
    let told = ear.take();
    let bots = "bots: 4, first LoadBot-1: Polaris stress run 0123abcd";
    assert_eq!(heard(&told, bots).len(), 1, "{told:?}");

    ticks(&mut room, 2);
    let told = ear.take();
    assert_eq!(heard(&told, "Stress message 1 [0123abcd]").len(), 1);
    let figures = tally.figures();
    assert_eq!((figures.lines, figures.events), (10, 20));
    assert!(figures.effects >= 3, "{figures:?}");
    // The rollers of the room stand still, but not these.
    assert!(!heard(&told, "rolls").is_empty() || !heard(&told, "leaps").is_empty());

    ticks(&mut room, 9);
    let figures = tally.figures();
    assert_eq!(figures.phase, LoadPhase::Completed);
    assert_eq!(counts(&figures), [0; 4]);
    let told = ear.take();
    assert_eq!(heard(&told, "removed").len(), 4);
    let entries = pages.take_all();
    assert!(entries.is_empty(), "{entries:?}");
}

#[test]
fn a_room_that_is_filled_stays_open_though_nobody_is_in_it() {
    let (mut room, _pages) = room_with_ledger(settings());
    let endless = Scenario {
        seconds: 0,
        ..SCENARIO
    };
    let tally = fill(&mut room, endless, fitting());
    let stays = (0..1000).all(|_| tick(&mut room) == Next::Run);
    assert!(stays);
    tally.ask_to_stop();
    assert_eq!(tally.phase(), LoadPhase::Stopping);
    load(&mut room, LoadCommand::Clear);
    assert_eq!(tally.phase(), LoadPhase::Completed);
    let closes = (0..1000).any(|_| tick(&mut room) == Next::Close);
    assert!(closes);
}

#[test]
fn whatever_is_missing_first_is_what_is_told() {
    let failed = |scenario, fitting| {
        let (mut room, _pages) = room_with_ledger(settings());
        let tally = fill(&mut room, scenario, fitting);
        let figures = tally.figures();
        assert_eq!(
            (figures.phase, counts(&figures)),
            (LoadPhase::Failed, [0; 4])
        );
        figures.error
    };
    let none = Fitting {
        item: Err("no furniture"),
        roller: Err("no roller"),
        trigger: Err("no box"),
        ..fitting()
    };
    assert_eq!(failed(SCENARIO, none.clone()), "no furniture");
    let without = Scenario {
        items: 0,
        rollers: 0,
        ..SCENARIO
    };
    assert_eq!(failed(without, none.clone()), "no box");
    let none = Fitting {
        item: fitting().item,
        ..none
    };
    assert_eq!(failed(SCENARIO, none), "no roller");
}

#[test]
fn a_room_that_never_opens_or_is_stopped_before_it_does_says_so() {
    let stress = |tally: &Arc<LoadTally>| Stress {
        scenario: SCENARIO,
        fitting: fitting(),
        tally: Arc::clone(tally),
    };
    let tally = Arc::new(LoadTally::default());
    drop(stress(&tally));
    assert_eq!(tally.figures().error, "room did not finish loading");

    let (mut room, _pages) = room_with_ledger(settings());
    let tally = Arc::new(LoadTally::default());
    tally.ask_to_stop();
    load(&mut room, LoadCommand::Fill(Box::new(stress(&tally))));
    assert_eq!(tally.phase(), LoadPhase::Completed);
}

#[test]
fn a_program_that_is_done_is_told_so_when_the_room_closes() {
    let (room, _pages, _ear, tally) = filled(SCENARIO);
    drop(room);
    assert_eq!(tally.phase(), LoadPhase::Completed);
}

#[test]
fn what_a_room_is_filled_with_is_nobody_s_to_keep() {
    let (mut room, pages, ear, _tally) = filled(SCENARIO);
    ear.take();
    room.apply(Command::PickUp(
        VisitId::new(1),
        ItemId::new(i32::MAX - 1_000_000),
    ));
    let told = ear.take();
    assert_ne!(told, [""; 0]);
    assert_eq!(pages.take_all(), []);
}
