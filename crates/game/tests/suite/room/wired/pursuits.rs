//! Quests and tasks of the day as variables, and as parts of a counter.

use std::sync::{Arc, Mutex};

use octane_game::furniture::wired::{
    Aim, Check, Deed, Holder, Layout, Maker, Moments, Operand, Operation, Order, Origins, Pursuit,
    Quantifier, Setup, Subject, Trigger, Upkeep, UserSource, Variable, VariableWatch,
};
use octane_game::{
    Assignment, Command, Entry, Exercise, Headway, Held, ItemId, Keeper, OpenTo, PursuitDeed,
    QuestHeadway, Settings, Syllabus, TaskHeadway, ToolWish, VariableEntry, VisitId, WebCall,
    WebSort, WiredCommand, WiredRules,
};
use octane_runtime::Room as _;

use super::super::stage::{Ear, arrival, tick};
use super::{Stage, effect, news, owner, says, tells, wants};

/// Seven seconds before a day begins in Greenwich, in thousandths of a second since 1970.
const LATE: i64 = 20_000 * 86_400_000 - 7_000;

/// The box that most tests are about: the first of the first stack.
const BOX: i32 = 10;

fn quest(id: i32, code: &str, open_to: OpenTo) -> Assignment {
    Assignment {
        id,
        campaign: "chat".to_owned(),
        code: code.to_owned(),
        order: id,
        needed: 5,
        open_to,
        ..Assignment::default()
    }
}

/// What there is: two quests in a row and a third nobody lets wired do anything with, and a task.
fn rules() -> WiredRules {
    let quests = [
        quest(1, "first", OpenTo::named("1")),
        quest(2, "second", OpenTo::All),
        Assignment {
            campaign: "walk".to_owned(),
            ..quest(3, "third", OpenTo::None)
        },
    ];
    let task = Exercise {
        id: 4,
        code: "dance".to_owned(),
        needed: 3,
        open_to: OpenTo::All,
    };
    WiredRules {
        syllabus: Arc::new(Syllabus::new(quests, [task])),
        ..WiredRules::default()
    }
}

fn about(of: Aim, code: &str) -> Setup {
    Setup::Pursuit(Pursuit::new(of, "far", code, 0))
}

fn of(id: i32) -> Subject {
    Subject {
        variable: Some(Variable::Made(ItemId::new(id))),
        users: UserSource::Trigger,
        ..Subject::default()
    }
}

fn number(number: i32) -> Operand {
    Operand {
        number,
        ..Operand::default()
    }
}

fn gives(id: i32, with: i32, replaces: bool) -> Setup {
    effect(Deed::Give {
        what: of(id),
        number: number(with),
        replaces,
    })
}

fn adds(id: i32, by: i32) -> Setup {
    effect(Deed::Change {
        what: of(id),
        operation: Operation::Add,
        by: number(by),
    })
}

fn watches(id: i32) -> Setup {
    Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(Variable::Made(ItemId::new(id))),
        holder: Holder::User,
        moments: Moments::ALL,
        origins: Origins::ANY,
        ..VariableWatch::default()
    }))
}

fn is(id: i32, sought: i32) -> Setup {
    wants(
        false,
        Check::Compares {
            what: of(id),
            order: Order::Same,
            with: number(sought),
            quantifier: Quantifier::All,
        },
    )
}

fn stage(stacks: &[&[Setup]], kept: &[(i32, i32, Held)]) -> Stage {
    let settings = Settings {
        owner: owner(),
        wired: rules(),
        ..Settings::default()
    };
    let mut stage = Stage::opened(settings, Vec::new(), stacks);
    let kept = kept
        .iter()
        .map(|&(user, id, held)| (Keeper::Somebody(user), ItemId::new(id), held));
    stage.room = stage.room.with_variables(kept, LATE);
    stage
}

fn enter(stage: &mut Stage, headway: Headway) -> (VisitId, Ear) {
    let ear = Ear::default();
    let mut arrival = arrival(2, 2, &ear);
    arrival.headway = headway;
    stage.room.apply(Command::Enter(Box::new(arrival)));
    ear.take();
    stage.pages.take_all();
    (VisitId::new(2), ear)
}

/// What somebody is told when they say something.
fn told(stage: &mut Stage, visit: VisitId, text: &str, ear: &Ear) -> Vec<String> {
    stage.say(visit, text);
    whispers(ear)
}

fn whispers(ear: &Ear) -> Vec<String> {
    let heard = news(ear).into_iter();
    let whispers = heard.filter_map(|line| Some(line.split_once(" whispers ")?.1.to_owned()));
    whispers.collect()
}

fn deeds(stage: &Stage) -> Vec<PursuitDeed> {
    let entries = stage.pages.take_all().into_iter();
    let deeds = entries.filter_map(|entry| match entry {
        Entry::Pursued(_, deed) => Some(deed),
        _ => None,
    });
    deeds.collect()
}

fn on(progress: i32) -> QuestHeadway {
    QuestHeadway {
        progress,
        is_accepted: true,
        accepted_at: 50,
        completed_at: 0,
    }
}

fn with(quests: &[(i32, QuestHeadway)]) -> Headway {
    Headway {
        quests: quests.iter().copied().collect(),
        ..Headway::default()
    }
}

#[test]
fn a_quest_is_had_once_somebody_goes_on_it() {
    let stacks: &[&[Setup]] = &[
        &[about(Aim::Quest, "chat.first")],
        &[says("go"), gives(BOX, 2, false), effect(tells("given"))],
        &[watches(BOX), effect(tells("heard"))],
        &[says("two"), is(BOX, 2), effect(tells("it is two"))],
    ];
    let mut stage = stage(stacks, &[]);
    let (visit, ear) = enter(&mut stage, Headway::default());
    assert_eq!(told(&mut stage, visit, "go", &ear), ["heard", "given"]);
    let taken = PursuitDeed::Quest {
        quest: 1,
        is_taken: true,
        progress: Some(2),
    };
    assert_eq!(deeds(&stage), [taken]);
    assert_eq!(told(&mut stage, visit, "two", &ear), ["it is two"]);
    assert_eq!(
        told(&mut stage, visit, "go", &ear),
        ["given"],
        "they have it"
    );
    assert_eq!(deeds(&stage), []);
}

#[test]
fn completing_a_quest_is_heard_of_by_the_row_as_well() {
    let stacks: &[&[Setup]] = &[
        &[about(Aim::Quest, "first"), about(Aim::Chain, "chat")],
        &[says("go"), adds(BOX, 9)],
        &[watches(BOX), effect(tells("quest"))],
        &[watches(BOX + 1), effect(tells("row"))],
    ];
    let mut stage = stage(stacks, &[]);
    let (visit, ear) = enter(&mut stage, with(&[(1, on(1))]));
    assert_eq!(told(&mut stage, visit, "go", &ear), ["quest", "row"]);
    let done = PursuitDeed::Quest {
        quest: 1,
        is_taken: false,
        progress: Some(10),
    };
    assert_eq!(deeds(&stage), [done]);
    let same = told(&mut stage, visit, "go", &ear);
    assert_eq!(
        same, [""; 0],
        "it is completed, and nobody hears of it again"
    );
    assert_eq!(deeds(&stage), []);
}

#[test]
fn a_room_cannot_hand_out_the_quests_of_the_hotel() {
    let stacks: &[&[Setup]] = &[
        &[about(Aim::Quest, "walk.third")],
        &[says("go"), adds(BOX, 1), gives(BOX, 4, true)],
        &[watches(BOX), effect(tells("heard"))],
        &[says("three"), is(BOX, 3), effect(tells("it is three"))],
    ];
    let mut stage = stage(stacks, &[]);
    let (visit, ear) = enter(&mut stage, with(&[(3, on(3))]));
    assert_eq!(told(&mut stage, visit, "go", &ear), [""; 0]);
    assert_eq!(deeds(&stage), []);
    assert_eq!(told(&mut stage, visit, "three", &ear), ["it is three"]);
}

#[test]
fn what_the_hotel_says_counts_once_it_has_done_what_was_asked() {
    let stacks: &[&[Setup]] = &[
        &[about(Aim::Quest, "first")],
        &[says("go"), adds(BOX, 1)],
        &[watches(BOX), effect(tells("heard"))],
        &[says("two"), is(BOX, 2), effect(tells("it is two"))],
    ];
    let mut stage = stage(stacks, &[]);
    let (visit, ear) = enter(&mut stage, with(&[(1, on(1))]));
    let says_so =
        |headway, is_answer| WiredCommand::Headway(visit, Box::new(headway), is_answer).into();
    assert_eq!(told(&mut stage, visit, "go", &ear), ["heard"]);

    // It does not know of that yet.
    stage
        .room
        .apply(says_so(with(&[(1, on(1)), (3, on(1))]), false));
    assert_eq!(whispers(&ear), [""; 0]);
    assert_eq!(told(&mut stage, visit, "two", &ear), ["it is two"]);
    // It did as it was asked.
    stage
        .room
        .apply(says_so(with(&[(1, on(2)), (3, on(1))]), true));
    assert_eq!(whispers(&ear), [""; 0]);
    // They have got further by themselves.
    stage.room.apply(says_so(with(&[(1, on(3))]), false));
    assert_eq!(whispers(&ear), ["heard"]);
}

#[test]
fn a_task_begins_anew_at_midnight() {
    let stacks: &[&[Setup]] = &[
        &[about(Aim::Task, "dance")],
        &[says("go"), adds(BOX, 1)],
        &[watches(BOX), effect(tells("heard"))],
        &[says("none"), is(BOX, 0), effect(tells("it is nothing"))],
    ];
    let mut stage = stage(stacks, &[]);
    let headway = Headway {
        day: 19_999,
        tasks: [(
            4,
            TaskHeadway {
                repeats: 1,
                is_open: true,
            },
        )]
        .into(),
        ..Headway::default()
    };
    let (visit, ear) = enter(&mut stage, headway);
    assert_eq!(told(&mut stage, visit, "none", &ear), [""; 0]);
    assert_eq!(told(&mut stage, visit, "go", &ear), ["heard"]);
    assert_eq!(
        deeds(&stage),
        [PursuitDeed::Task {
            task: 4,
            repeats: 2
        }]
    );
    let mut heard = Vec::new();
    for _ in 0..16 {
        tick(&mut stage.room);
        heard.extend(whispers(&ear));
    }
    assert_eq!(heard, ["heard"]);
    assert_eq!(told(&mut stage, visit, "none", &ear), ["it is nothing"]);
}

fn counter() -> Setup {
    Setup::Maker(Maker::new(Holder::User, "points".to_owned(), true, 10))
}

/// The part of the counter that goes by a number.
const fn part(number: i32) -> i32 {
    700_000_000 + 16 * BOX + number + 1
}

#[test]
fn how_much_of_a_counter_is_reached_is_worked_out() {
    let goal = Setup::Pursuit(Pursuit::new(Aim::Quest, "", "", 4));
    let stacks: &[&[Setup]] = &[
        &[counter(), goal],
        &[says("go"), gives(BOX, 1, false), adds(BOX, 2)],
        &[says("say"), is(part(3), 75), effect(tells("three of four"))],
        &[watches(part(4)), effect(tells("less is left"))],
    ];
    let mut stage = stage(stacks, &[]);
    let (visit, ear) = enter(&mut stage, Headway::default());
    let heard = told(&mut stage, visit, "go", &ear);
    assert!(heard.iter().all(|line| line == "less is left"), "{heard:?}");
    assert_ne!(heard, [""; 0]);
    assert_eq!(told(&mut stage, visit, "say", &ear), ["three of four"]);
}

#[test]
fn a_table_goes_by_what_a_counter_is_today() {
    let text = r#"{"name":"list","valueShape":"array","arrayFormat":"simple","arrayMode":"list","maxEntries":3}"#;
    let layout = Layout::described(&serde_json::from_str(text).unwrap(), 3);
    let list = Maker::new(Holder::Room, "list".to_owned(), false, 10);
    let list = Setup::Maker(list.laid_out(layout.unwrap()));
    // It puts in a row with what the counter of whoever says so is.
    let text = r#"{"variableType":1,"variableItemId":20,"operation":0,"ownerSource":0,"fieldInputs":{"1":
        {"mode":1,"variableType":2,"variableItemId":10,"variableToken":"custom:10","variableSource":0}}}"#;
    let puts = Deed::Tabulate(Box::new(Upkeep::read(text).unwrap().0));
    let daily = Setup::Pursuit(Pursuit::new(Aim::Task, "", "", 0));
    let stacks: &[&[Setup]] = &[
        &[counter(), daily],
        &[list],
        &[says("put"), effect(puts)],
        &[says("add"), adds(BOX, 2)],
    ];
    let yesterday = Held {
        number: Some(7),
        since: 50,
        changed: 60,
    };
    let mut stage = stage(stacks, &[(2, BOX, yesterday)]);
    let (visit, ear) = enter(&mut stage, Headway::default());
    let mut puts = |text| {
        told(&mut stage, visit, text, &ear);
        told(&mut stage, visit, "put", &ear);
        let entries = stage.pages.take_all().into_iter();
        let mut tables = entries.filter_map(|entry| match entry {
            Entry::Variable(VariableEntry::Tabled(_, _, entry)) => Some(entry.table),
            _ => None,
        });
        let table = tables.next_back().unwrap();
        let rows = table.rows();
        rows.flat_map(|(_, row)| table.numbers(row).collect::<Vec<_>>())
            .map(|(_, number)| number)
            .collect::<Vec<_>>()
    };
    assert_eq!(puts("nothing"), [0]);
    assert_eq!(puts("add"), [0, 2]);
}

#[test]
fn a_counter_beside_a_task_begins_at_nothing_every_day() {
    let daily = Setup::Pursuit(Pursuit::new(Aim::Task, "", "", 0));
    let stacks: &[&[Setup]] = &[
        &[counter(), daily],
        &[says("go"), adds(BOX, 0)],
        &[says("add"), adds(BOX, 2)],
        &[says("say"), is(BOX, 2), effect(tells("two"))],
    ];
    let yesterday = Held {
        number: Some(7),
        since: 50,
        changed: 60,
    };
    let mut stage = stage(stacks, &[(2, BOX, yesterday)]);
    let (visit, ear) = enter(&mut stage, Headway::default());
    told(&mut stage, visit, "go", &ear);
    let is_written = |entry: &Entry| matches!(entry, Entry::Variable(_));
    assert!(
        !stage.pages.take_all().iter().any(is_written),
        "it is nothing already"
    );
    told(&mut stage, visit, "add", &ear);
    assert!(stage.pages.take_all().iter().any(is_written));
    assert_eq!(told(&mut stage, visit, "say", &ear), ["two"]);
    for _ in 0..16 {
        tick(&mut stage.room);
    }
    assert_eq!(told(&mut stage, visit, "say", &ear), [""; 0]);
}

/// What somebody has had of the counter since the day before.
const YESTERDAY: Held = Held {
    number: Some(7),
    since: 50,
    changed: 60,
};

/// Whether what has just changed was this before.
fn was(sought: i32) -> Setup {
    let what = Subject {
        variable: Some(Variable::BuiltIn("@event.variable_update.old_value".into())),
        holder: Holder::Context,
        ..Subject::default()
    };
    wants(
        false,
        Check::Compares {
            what,
            order: Order::Same,
            with: number(sought),
            quantifier: Quantifier::All,
        },
    )
}

#[test]
fn a_program_is_told_what_a_counter_is_today() {
    let daily = Setup::Pursuit(Pursuit::new(Aim::Task, "", "", 0));
    let mut stage = stage(&[&[counter(), daily]], &[(3, BOX, YESTERDAY)]);
    let told = Arc::new(Mutex::new(Vec::new()));
    let hears = Arc::clone(&told);
    let call = WebCall::new(move |room| {
        let points = room.variables().remove(0);
        let mut told = hears.lock().unwrap();
        told.push(room.value_of(&points, WebSort::Users, 3).unwrap());
        told.extend(
            room.holders(&points, WebSort::Users)
                .iter()
                .map(|one| one.1),
        );
    });
    stage.room.apply(WiredCommand::Browse(call).into());
    // When it was changed is what is written down.
    let today = Held {
        number: Some(0),
        ..YESTERDAY
    };
    assert_eq!(*told.lock().unwrap(), [today; 2]);
}

#[test]
fn whoever_looks_is_told_what_a_counter_is_today() {
    let daily = Setup::Pursuit(Pursuit::new(Aim::Task, "", "", 4));
    let mut stage = stage(&[&[counter(), daily]], &[(1, BOX, YESTERDAY)]);
    let (owner, own) = stage.enter_owner();
    let mut looks = |id: i32| {
        news(&own);
        let ask = ToolWish::ShowHolders(format!("user:{id}"));
        stage.room.apply(WiredCommand::Tool(owner, ask).into());
        news(&own)
    };
    assert_eq!(looks(BOX), ["the last of its holders: 1=0"]);
    let reached = looks(part(3));
    assert_eq!(reached, ["the last of its holders: 1=0"], "nor is a part");
}

#[test]
fn what_a_counter_was_when_it_is_taken_is_what_it_was_that_day() {
    let daily = Setup::Pursuit(Pursuit::new(Aim::Task, "", "", 0));
    let stacks: &[&[Setup]] = &[
        &[counter(), daily],
        &[says("take"), effect(Deed::Take(of(BOX)))],
        &[watches(BOX), was(0), effect(tells("nothing"))],
        &[watches(BOX), was(7), effect(tells("seven"))],
    ];
    let mut one = stage(stacks, &[(2, BOX, YESTERDAY)]);
    let (visit, ear) = enter(&mut one, Headway::default());
    assert_eq!(told(&mut one, visit, "take", &ear), ["nothing"]);
    // And so it is if it is taken from everybody at once.
    let mut all = stage(stacks, &[(2, BOX, YESTERDAY)]);
    let (_, ear) = enter(&mut all, Headway::default());
    let (owner, _) = all.enter_owner();
    let clears = ToolWish::Clear("user:10".to_owned());
    all.room.apply(WiredCommand::Tool(owner, clears).into());
    assert_eq!(whispers(&ear), ["nothing"]);
}
