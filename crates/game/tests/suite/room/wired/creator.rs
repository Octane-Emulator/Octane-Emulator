//! What the creator tools show and do in a room, and the boxes that write something down for them.

use std::cell::Cell;
use std::time::Duration;

use jiff::tz::TimeZone;
use polaris_game::furniture::wired::{
    Aspects, Beat, Check, Deed, FurniSource, Heading, LogLevel, Looks, Note, Picks, Quantifier,
    Setup, Snapshot, Trigger, Turn, UserSource, Watch,
};
use polaris_game::{
    About, Command, Direction, Entry, Item, ItemId, LogQuery, Monitor, MonitorRules, MonitorWish,
    Placement, Rights, Settings, Sway, Trouble, VisitId, WiredCommand, WiredPass, WiredRules,
};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, at, enter, settle, tick};
use super::{
    CARPET, FURNITURE, LAMP, Stage, after, effect, news, picked, piece, says, tells, toggle,
    toggles, wants,
};

fn note(text: &str, level: LogLevel, users: UserSource, is_negative: bool) -> Setup {
    effect(Deed::Note(Note {
        text: text.to_owned(),
        level,
        users,
        is_negative,
    }))
}

/// What the monitor has, as whoever asks for it hears.
fn monitor(stage: &mut Stage, visit: VisitId, ear: &Ear) -> Vec<String> {
    news(ear);
    let wish = MonitorWish::Everything { clears: false };
    stage.room.apply(WiredCommand::Watch(visit, wish).into());
    news(ear)
}

/// An effect that moves something to the east.
fn east(ids: &[i32]) -> Setup {
    effect(Deed::Move {
        picks: picked(ids),
        heading: Heading(5),
        turn: Turn::default(),
    })
}

/// A room in which wired may only do so much, with a lamp that is switched when somebody says `go`.
fn with_rules(monitor: MonitorRules, stack: &[Setup]) -> Stage {
    let rules = WiredRules {
        monitor,
        ..WiredRules::default()
    };
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    Stage::by(rules, vec![lamp], &[stack])
}

#[test]
fn boxes_write_down_a_line_for_whoever_builds_with_them() {
    let nobody_there = Setup::Condition(polaris_game::furniture::wired::Condition {
        is_negated: true,
        check: Check::Occupied {
            picks: picked(&[CARPET]),
            quantifier: Quantifier::All,
        },
    });
    let mut stage = Stage::with(&[&[
        says("go"),
        nobody_there,
        note(
            "somebody was here",
            LogLevel::Warning,
            UserSource::Trigger,
            false,
        ),
        note("in the way", LogLevel::Error, UserSource::Selector, true),
    ]]);
    let (owner, ear) = stage.enter_owner();
    let (guest, other) = enter(&mut stage.room, 2);
    stage.say(guest, "go");
    stage.say(guest, "go");
    let told = ["work 20, 0 waiting, stopped for 0\
         ; WARNING WIRED_LOG 12: somebody was here [user 2]\
         ; WARNING WIRED_LOG 12: somebody was here [user 2]"];
    assert_eq!(monitor(&mut stage, owner, &ear), told);

    settle(&mut stage.room, guest, FURNITURE);
    stage
        .room
        .apply(WiredCommand::Watch(owner, MonitorWish::Clear).into());
    stage.say(guest, "go");
    let told = ["work 10, 0 waiting, stopped for 0\
         ; WARNING NO_TARGETS 10: Nothing to act on: user source the selector\
         ; ERROR WIRED_LOG 13: in the way"];
    assert_eq!(
        monitor(&mut stage, owner, &ear),
        told,
        "and nobody is named"
    );
    assert_eq!(monitor(&mut stage, guest, &other), [""; 0]);
}

#[test]
fn only_so_many_are_named() {
    let everybody = polaris_game::furniture::wired::Selector {
        narrows: false,
        inverts: false,
        seeks: polaris_game::furniture::wired::Sought::Sorts(
            polaris_game::furniture::wired::Sorts::of(1),
        ),
    };
    let mut stage = Stage::with(&[&[
        says("go"),
        Setup::Selector(everybody),
        note("there", LogLevel::Note, UserSource::Selector, false),
    ]]);
    let (owner, ear) = stage.enter_owner();
    for user in 2..=12 {
        enter(&mut stage.room, user);
    }
    stage.say(owner, "go");
    let told = monitor(&mut stage, owner, &ear).concat();
    assert!(told.contains("there [user 1, user 2, "), "{told}");
    assert!(told.ends_with("user 10 +2]"), "{told}");
}

#[test]
fn only_whoever_sets_boxes_clears_the_monitor() {
    let mut stage = Stage::with(&[&[
        says("go"),
        note("x", LogLevel::Note, UserSource::Trigger, false),
    ]]);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    let entitle = |may_set| {
        let pass = WiredPass {
            may_look: true,
            may_set,
            ..WiredPass::default()
        };
        Command::Entitle(owner, Rights::Owner, pass)
    };
    stage.room.apply(entitle(Sway::Nothing));
    let clears = MonitorWish::Everything { clears: true };
    stage
        .room
        .apply(WiredCommand::Watch(owner, MonitorWish::Clear).into());
    stage
        .room
        .apply(WiredCommand::Watch(owner, clears.clone()).into());
    let told = monitor(&mut stage, owner, &ear).concat();
    assert!(told.contains("WIRED_LOG"), "{told}");

    stage.room.apply(entitle(Sway::Everything));
    stage.room.apply(WiredCommand::Watch(owner, clears).into());
    let told = monitor(&mut stage, owner, &ear).concat();
    assert!(!told.contains("WIRED_LOG"), "{told}");
}

#[test]
fn wired_does_only_so_much_work_in_a_while() {
    let rules = MonitorRules {
        work: 10,
        ..MonitorRules::default()
    };
    let mut stage = with_rules(rules, &[says("go"), toggles(&[LAMP])]);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    assert_eq!(news(&ear), ["1=1 10=1 11=1", "0 says go"]);
    stage.say(owner, "go");
    assert_eq!(news(&ear), ["0 says go"], "there is no time for it");
    let told = monitor(&mut stage, owner, &ear).concat();
    let why = "work 12, 0 waiting, stopped for 0; ERROR EXECUTION_CAP 10: ";
    assert!(told.starts_with(why), "{told}");

    stage.ticks(2, &ear);
    stage.say(owner, "go");
    assert_eq!(news(&ear), ["1=2 10=0 11=0", "0 says go"]);
}

#[test]
fn only_so_much_waits_at_once() {
    let rules = MonitorRules {
        waiting: 1,
        ..MonitorRules::default()
    };
    let later = |delay| after(delay, toggle(&[LAMP]));
    let mut stage = with_rules(rules, &[says("go"), later(1), later(2)]);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    let told = monitor(&mut stage, owner, &ear).concat();
    assert!(told.contains(" 1 waiting"), "{told}");
    assert!(told.contains("; ERROR DELAYED_EVENTS_CAP 10: "), "{told}");

    let heard = stage.ticks(3, &ear).concat();
    let switched = heard
        .iter()
        .filter(|heard| heard.contains("item 1 is"))
        .count();
    assert_eq!(switched, 1, "{heard:?}");
    let told = monitor(&mut stage, owner, &ear).concat();
    assert!(told.contains(" 0 waiting"), "{told}");
}

#[test]
fn stacks_that_take_long_are_told_of() {
    /// Every look at it takes a tenth of a second.
    fn slow() -> Duration {
        thread_local!(static LOOKED: Cell<u64> = const { Cell::new(0) });
        LOOKED.with(|looked| {
            looked.set(looked.get() + 1);
            Duration::from_millis(100 * looked.get())
        })
    }
    let rules = MonitorRules {
        slow_windows: 1,
        ..MonitorRules::default()
    };
    let mut stage = with_rules(rules, &[says("go"), toggles(&[LAMP])]);
    stage.room = stage.room.with_stopwatch(slow);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    stage.ticks(3, &ear);
    let told = monitor(&mut stage, owner, &ear).concat();
    assert!(told.contains("EXECUTOR_OVERLOAD"), "{told}");
}

#[test]
fn wired_is_stopped_for_a_while_where_too_much_comes_of_it() {
    let rules = WiredRules {
        monitor: MonitorRules {
            events: 1,
            stops_for: 60_000,
            ..MonitorRules::default()
        },
        ..WiredRules::default()
    };
    let off = Setup::Trigger(Trigger::WalksOff(picked(&[LAMP, CARPET])));
    let floor = vec![
        piece(LAMP, "default", 1, FURNITURE, 0.1),
        piece(CARPET, "default", 1, FURNITURE, 0.0),
    ];
    let stacks: [&[Setup]; 2] = [
        &[says("go"), east(&[LAMP, CARPET])],
        &[off, effect(tells("off"))],
    ];
    let mut stage = Stage::by(rules, floor, &stacks);
    let (owner, ear) = stage.enter_owner();
    settle(&mut stage.room, owner, FURNITURE);
    let (guest, _) = enter(&mut stage.room, 2);
    settle(&mut stage.room, guest, FURNITURE);
    // Both of them are off them then.
    stage.say(guest, "go");
    let stopped = stage.pages.take_all();
    let stopped = stopped
        .iter()
        .filter(|entry| matches!(entry, Entry::WiredStopped(1)));
    let stopped = stopped.count();
    let told = monitor(&mut stage, owner, &ear).concat();
    assert_eq!(stopped, 1, "{told}");
    assert!(told.contains("stopped for 60"), "{told}");
    assert!(told.contains("; ERROR KILLED"), "{told}");

    stage.ticks(118, &ear);
    stage.say(owner, "go");
    assert_eq!(news(&ear), ["0 says go"]);
    stage.ticks(4, &ear);
    stage.say(owner, "go");
    assert!(news(&ear).len() > 1, "it goes on by itself");
}

#[test]
fn people_who_do_too_much_do_not_have_it_stopped() {
    let rules = MonitorRules {
        events: 2,
        stops_for: 60_000,
        ..MonitorRules::default()
    };
    let mut stage = with_rules(rules, &[says("go"), toggles(&[LAMP])]);
    for user in 2..=5 {
        let (guest, _) = enter(&mut stage.room, user);
        stage.say(guest, "go");
    }
    let switched = stage.pages.take_all();
    assert_eq!(switched.len(), 2, "{switched:?}");
}

#[test]
fn what_comes_of_something_is_only_so_deep_in_the_middle_of_it() {
    let rules = MonitorRules {
        depth: 1,
        ..MonitorRules::default()
    };
    let rules = WiredRules {
        monitor: rules,
        ..WiredRules::default()
    };
    let changed = Setup::Trigger(Trigger::Changed(Watch {
        source: FurniSource::Picked,
        states: vec![(ItemId::new(LAMP), String::new())],
        ..Watch::default()
    }));
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let stacks: [&[Setup]; 2] = [
        &[says("go"), toggles(&[LAMP])],
        &[changed, effect(tells("on"))],
    ];
    let mut stage = Stage::by(rules, vec![lamp], &stacks);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    assert_eq!(news(&ear), ["1=1 10=1 11=1", "0 says go"]);
    let told = monitor(&mut stage, owner, &ear).concat();
    let why = "RECURSION_TIMEOUT 0: Recursion depth 2/1 while handling FURNI_STATE_UPDATED";
    assert!(told.contains(why), "{told}");
}

#[test]
fn a_stack_moves_all_it_is_to_or_nothing() {
    let statue = |id, x| {
        let mut statue = piece(id, "default", 1, at(x, 1), 0.0);
        let mut definition = (*statue.item.definition).clone();
        definition.allows_stacking = false;
        statue.item.definition = std::sync::Arc::new(definition);
        statue
    };
    // The second would have to go through the wall of the room, or whatever is there.
    let floor = vec![statue(LAMP, 1), statue(CARPET, 1)];
    let mut floor = floor;
    floor[1].position = at(1, 2);
    floor.push({
        let mut third = statue(3, 2);
        third.position = at(2, 2);
        third
    });
    let stack = [
        says("go"),
        wants(false, Check::MovesFit),
        east(&[LAMP]),
        east(&[CARPET]),
    ];
    let mut stage = Stage::around(floor, &[&stack]);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    let heard = news(&ear).concat() + &stage.ticks(1, &ear).concat().concat();
    assert!(!heard.contains("slides"), "{heard}");

    stage.room.apply(Command::PickUp(owner, ItemId::new(3)));
    news(&ear);
    stage.say(owner, "go");
    let heard = news(&ear).concat() + &stage.ticks(1, &ear).concat().concat();
    assert_eq!(heard.matches("slides").count(), 2, "{heard}");
}

/// Whether the condition is met in each of 40 rooms, and whether the lamp goes anywhere, if it is to go east or west after
/// so long and the west is taken.
fn tries_two_ways(delay: i32) -> Vec<(bool, bool)> {
    let mut blocked = piece(CARPET, "default", 1, at(1, 1), 0.0);
    let mut definition = (*blocked.item.definition).clone();
    definition.allows_stacking = false;
    blocked.item.definition = std::sync::Arc::new(definition);
    let either_way = Deed::Move {
        picks: picked(&[LAMP]),
        heading: Heading(2),
        turn: Turn::default(),
    };
    let stack = [
        says("go"),
        wants(false, Check::MovesFit),
        after(delay, either_way),
    ];
    let tries = (1..=40).map(|seed| {
        let floor = vec![piece(LAMP, "default", 1, FURNITURE, 0.0), blocked.clone()];
        let settings = Settings {
            seed,
            ..Settings::default()
        };
        let mut stage = Stage::opened(settings, floor, &[&stack]);
        let (owner, ear) = stage.enter_owner();
        stage.say(owner, "go");
        let mut heard = news(&ear);
        heard.extend(stage.ticks(4, &ear).concat());
        let heard = heard.concat();
        (heard.contains("11=1"), heard.contains("to 3,1"))
    });
    tries.collect()
}

#[test]
fn what_goes_at_once_goes_the_way_that_was_looked_at() {
    let tries = tries_two_ways(0);
    assert!(tries.iter().all(|(is_met, goes)| is_met == goes));
    assert!(tries.contains(&(true, true)) && tries.contains(&(false, false)));

    // By the time what waits goes off, chance decides anew.
    let tries = tries_two_ways(2);
    assert!(
        tries.contains(&(true, true)) && tries.contains(&(true, false)),
        "{tries:?}"
    );
    assert!(!tries.contains(&(false, true)));
}

#[test]
fn as_much_is_kept_as_can_be_told_of() {
    let mut monitor = Monitor::default();
    monitor.report(Trouble::Stopped, 1, "too much", About::named("room"));
    let long = "\u{6f22}".repeat(1_000);
    for at in 2..=250 {
        monitor.write(LogLevel::Note, at, &long, About::new("Log", 5));
    }
    monitor.write(LogLevel::Note, 251, "last", About::new("Log", 5));
    let everything = monitor.everything(300).expect("it fits");
    let query = LogQuery {
        page: 1,
        size: 200,
        level: -1,
        source: -1,
        text: String::new(),
    };
    let page = monitor.page(&query, &TimeZone::UTC).expect("it fits");
    for packet in [everything, page] {
        let has = |text: &str| {
            let parts = packet.frame().windows(text.len());
            parts.filter(|part| *part == text.as_bytes()).count()
        };
        assert!((90..200).contains(&has(&long)), "{}", has(&long));
        assert!(has("last") > 0 && has("too much") > 0);
    }
}

/// A box that remembers that the lamp was on, lay a square further and was turned.
fn remembers() -> Setup {
    effect(Deed::Restore(Snapshot {
        aspects: Aspects {
            state: true,
            rotation: true,
            position: true,
            altitude: false,
        },
        looks: vec![Looks {
            id: ItemId::new(LAMP),
            state: "2".to_owned(),
            rotation: 2,
            square: (3, 1),
            z: 0.0,
            wall: None,
        }],
        source: FurniSource::Picked,
        quantifier: Quantifier::All,
    }))
}

#[test]
fn whoever_sets_a_box_has_furniture_put_back_as_it_was_when_that_was_set() {
    let changed = Setup::Trigger(Trigger::Changed(Watch {
        source: FurniSource::Picked,
        states: vec![(ItemId::new(LAMP), String::new())],
        ..Watch::default()
    }));
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let stacks: [&[Setup]; 2] = [&[says("go"), remembers()], &[changed, effect(tells("on"))]];
    let mut stage = Stage::around(vec![lamp], &stacks);
    let (owner, ear) = stage.enter_owner();
    let (guest, _) = enter(&mut stage.room, 2);
    news(&ear);
    let apply = |visit| WiredCommand::ApplySnapshot(visit, ItemId::new(11)).into();
    stage.room.apply(apply(guest));
    assert_eq!(news(&ear), [""; 0]);

    stage.room.apply(apply(owner));
    let heard = news(&ear).concat();
    assert!(heard.contains("1=2"), "{heard}");
    assert!(!heard.contains("20=1"), "nothing goes off: {heard}");
    let entries = stage.pages.take_all();
    let Some(Entry::Changed(record)) = entries.last() else {
        panic!("it is written down: {entries:?}");
    };
    assert_eq!(record.state, "2");
    assert!(
        format!("{:?}", record.spot).contains("x: 3, y: 1"),
        "{record:?}"
    );

    // There is nothing to put back of a box that remembers nothing.
    let nothing = WiredCommand::ApplySnapshot(owner, ItemId::new(10)).into();
    stage.room.apply(nothing);
    assert_eq!(news(&ear), [""; 0]);
}

fn from_inventory(id: i32) -> Item {
    piece(id, "default", 3, FURNITURE, 0.0).item
}

#[test]
fn everything_is_written_down_as_it_was_when_the_room_opened() {
    let mut stage = Stage::with(&[&[says("go"), toggles(&[LAMP, 5])]]);
    let (owner, _) = stage.enter_owner();
    let place = Placement::Floor(at(1, 2), Direction::North);
    let new = Box::new(from_inventory(5));
    stage.room.apply(Command::Place(owner, new, place));
    stage.room.apply(Command::Move(
        owner,
        ItemId::new(5),
        at(2, 2),
        Direction::East,
    ));
    stage.room.apply(Command::Move(
        owner,
        ItemId::new(LAMP),
        at(1, 1),
        Direction::East,
    ));
    stage.say(owner, "go");
    stage.pages.take_all();

    stage.room.apply(WiredCommand::RollBack.into());
    let mut written: Vec<String> = Vec::new();
    for entry in stage.pages.take_all() {
        let Entry::Changed(record) = entry else {
            panic!("nothing else is: {entry:?}");
        };
        written.push(format!("{}: {} {:?}", record.id, record.state, record.spot));
    }
    written.sort();
    // The boxes are as they were, and so is the carpet.
    assert_eq!(written.len(), 2, "{written:?}");
    assert!(written[0].starts_with("1: 0 "), "{written:?}");
    assert!(written[0].contains("x: 2, y: 1") && written[0].contains("North"));
    assert!(written[1].starts_with("5: 0 "), "{written:?}");
    assert!(written[1].contains("x: 1, y: 2") && written[1].contains("North"));
}

#[test]
fn whoever_tries_a_room_out_builds_nothing_in_it() {
    let mut stage = Stage::with(&[&[says("go"), toggles(&[LAMP])]]);
    let (owner, ear) = stage.enter_owner();
    let pass = |is_testing| WiredPass {
        may_look: true,
        may_set: Sway::Everything,
        is_testing,
        ..WiredPass::default()
    };
    stage
        .room
        .apply(Command::Entitle(owner, Rights::Owner, pass(true)));
    news(&ear);

    let place = Placement::Floor(at(1, 2), Direction::North);
    let new = Box::new(from_inventory(5));
    stage.room.apply(Command::Place(owner, new, place));
    let entries = stage.pages.take_all();
    let is_given_back = matches!(&entries[..], [Entry::Refused(_, id)] if *id == ItemId::new(5));
    assert!(is_given_back, "{entries:?}");
    let refused = news(&ear);
    assert_eq!(refused.len(), 1, "{refused:?}");

    let lamp = ItemId::new(LAMP);
    stage
        .room
        .apply(Command::Move(owner, lamp, at(1, 1), Direction::East));
    stage.room.apply(Command::PickUp(owner, lamp));
    stage.room.apply(Command::Use(owner, lamp));
    stage.room.apply(Command::UseAt(owner, lamp, 0));
    let entries = stage.pages.take_all();
    assert!(entries.is_empty(), "{entries:?}");

    // What wired does is what they are there to see.
    news(&ear);
    stage.say(owner, "go");
    assert_eq!(news(&ear), ["1=1 10=1 11=1", "0 says go"]);

    stage
        .room
        .apply(Command::Entitle(owner, Rights::Owner, pass(false)));
    stage.pages.take_all();
    stage.room.apply(Command::Use(owner, lamp));
    assert_eq!(stage.pages.take_all().len(), 1);
}

#[test]
fn what_is_picked_and_is_not_there_is_told() {
    let nothing = Setup::Effect(polaris_game::furniture::wired::Effect {
        delay: polaris_game::furniture::wired::Delay::of(0).unwrap(),
        deed: Deed::Toggle {
            picks: Picks {
                source: FurniSource::Selector,
                items: Vec::new(),
            },
            backwards: false,
        },
    });
    let mut stage = Stage::with(&[&[says("go"), nothing]]);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    let told = monitor(&mut stage, owner, &ear).concat();
    let why = "; WARNING NO_TARGETS 10: Nothing to act on: furni source the selector";
    assert!(told.ends_with(why), "{told}");
}

/// There are three stacks that go off in every pulse, each with a lamp of its own.
#[test]
fn a_hotel_that_lets_time_do_more_is_told_of_each_pulse_at_once() {
    let told = |timers| {
        let rules = WiredRules {
            monitor: MonitorRules {
                timers,
                work: 100_000,
                ..MonitorRules::default()
            },
            ..WiredRules::default()
        };
        let lamps = [1, 2, 3];
        let floor = lamps.map(|id| piece(id, "default", 3, at(1, u16::try_from(id).unwrap()), 0.0));
        let every = || Setup::Trigger(Trigger::Every(Beat::Short, 50));
        let stacks = lamps.map(|id| [every(), toggles(&[id])]);
        let stacks: Vec<&[Setup]> = stacks.iter().map(<[Setup; 2]>::as_slice).collect();
        let mut stage = Stage::by(rules, floor.into(), &stacks);
        let (_, ear) = stage.enter_owner();
        stage.ticks(3, &ear);
        tick(&mut stage.room);
        ear.take()
    };
    let (one_by_one, together) = (told(200), told(201));
    let states = |heard: &[String]| -> Vec<String> {
        let packets = heard
            .iter()
            .filter(|packet| packet.contains("1=") || packet.contains("3="));
        packets.cloned().collect()
    };
    // There are ten pulses in a cycle.
    assert_eq!(together.len(), 20, "{together:?}");
    assert_eq!(states(&together).len(), 10, "{together:?}");
    assert!(one_by_one.len() > 40, "{one_by_one:?}");
    let last = |heard: &[String], lamp: &str| {
        let mut words = heard.iter().flat_map(|packet| packet.split(' '));
        words
            .rfind(|word| word.starts_with(lamp))
            .map(str::to_owned)
    };
    for lamp in ["1=", "2=", "3="] {
        let is = last(&together, lamp);
        assert!(is.is_some());
        assert_eq!(is, last(&one_by_one, lamp), "it comes to the same");
    }
}
