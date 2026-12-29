//! Variables that boxes make, and what stacks do with them.

use polaris_game::furniture::wired::{
    Age, Check, Deed, Holder, Lasting, Maker, Moments, Operand, Operation, Order, Origins,
    Quantifier, Setup, Subject, Trigger, Unit, UserSource, Variable, VariableWatch,
};
use polaris_game::{Command, Entry, Held, ItemId, Keeper, VariableEntry, VisitId};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, settle, tick};
use super::{
    CARPET, FURNITURE, LAMP, Stage, after, effect, news, picked, piece, says, tells, toggles, wants,
};

/// The box that makes the variable most tests are about: the first of the first stack.
const POINTS: i32 = 10;

/// When the rooms opened, in thousandths of a second since 1970.
const OPENED: i64 = 1_800_000_000_000;

fn makes(of: Holder, lasts: Lasting) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of,
        name: "points".to_owned(),
        has_value: true,
        lasts,
    })
}

/// The variable of a box, had by whoever set the stack off, by the lamp, or by the room.
fn of(holder: Holder, id: i32) -> Subject {
    Subject {
        cell: None,
        variable: Some(Variable::Made(ItemId::new(id))),
        holder,
        furni: picked(&[LAMP]),
        users: UserSource::Trigger,
    }
}

fn number(number: i32) -> Operand {
    Operand {
        number,
        ..Operand::default()
    }
}

fn gives(what: Subject, with: i32) -> Setup {
    effect(Deed::Give {
        what,
        number: number(with),
        replaces: false,
    })
}

fn changes(what: Subject, operation: Operation, by: i32) -> Setup {
    effect(Deed::Change {
        what,
        operation,
        by: number(by),
    })
}

fn watches(holder: Holder, id: i32, moments: &[Moments]) -> Setup {
    let moments: Vec<_> = moments.iter().map(|&moment| (moment, true)).collect();
    Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(Variable::Made(ItemId::new(id))),
        holder,
        moments: Moments::of(&moments),
        origins: Origins::ANY,
        ..VariableWatch::default()
    }))
}

/// A room that knows what time it is, with nothing remembered from before.
fn stage(stacks: &[&[Setup]]) -> Stage {
    reopened(stacks, &[])
}

/// The same with what was remembered.
fn reopened(stacks: &[&[Setup]], kept: &[(Keeper, i32, Held)]) -> Stage {
    let mut stage = Stage::with(stacks);
    let kept = kept
        .iter()
        .map(|&(keeper, id, held)| (keeper, ItemId::new(id), held));
    stage.room = stage.room.with_variables(kept, OPENED);
    stage
}

fn had(number: i32, since: i32, changed: i32) -> Held {
    let at = |seconds| 1_800_000_000 + seconds;
    Held {
        number: Some(number),
        since: at(since),
        changed: at(changed),
    }
}

/// What was written down of variables since last asked.
fn noted(stage: &Stage) -> Vec<VariableEntry> {
    let entries = stage.pages.take_all().into_iter();
    let variables = entries.filter_map(|entry| match entry {
        Entry::Variable(entry) => Some(entry),
        _ => None,
    });
    variables.collect()
}

/// What a room has written down for good of what somebody has.
fn kept(keeper: Keeper, held: Held) -> VariableEntry {
    VariableEntry::Kept(keeper, ItemId::new(POINTS), held)
}

/// What is told to people when somebody says something.
fn told(stage: &mut Stage, visit: VisitId, text: &str, ear: &Ear) -> Vec<String> {
    stage.say(visit, text);
    let whispers = news(ear)
        .into_iter()
        .filter(|line| line.contains("whispers"));
    whispers
        .map(|line| line.replace("0 whispers ", ""))
        .collect()
}

const USER: Keeper = Keeper::Somebody(2);

#[test]
fn whoever_says_the_word_gets_a_variable_that_is_kept_for_good() {
    let user = of(Holder::User, POINTS);
    let mut stage = stage(&[
        &[makes(Holder::User, Lasting::Always)],
        &[says("get"), gives(user.clone(), 5)],
        &[says("more"), changes(user.clone(), Operation::Add, 3)],
        &[says("lose"), effect(Deed::Take(user))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);

    stage.say(visit, "more");
    assert_eq!(noted(&stage), [], "they have none yet");
    stage.ticks(2, &ear);
    stage.say(visit, "get");
    assert_eq!(noted(&stage), [kept(USER, had(5, 1, 1))]);
    stage.say(visit, "get");
    assert_eq!(noted(&stage), [], "they have it already");
    stage.ticks(2, &ear);
    stage.say(visit, "more");
    assert_eq!(noted(&stage), [kept(USER, had(8, 1, 2))]);
    stage.say(visit, "lose");
    assert_eq!(
        noted(&stage),
        [VariableEntry::Lost(USER, ItemId::new(POINTS))]
    );
}

#[test]
fn what_is_only_for_the_visit_is_gone_with_them() {
    let user = of(Holder::User, POINTS);
    for (lasts, says_so) in [(Lasting::Visit, false), (Lasting::Always, true)] {
        let has = Check::Has {
            by_row: false,
            what: user.clone(),
            quantifier: Quantifier::All,
        };
        let mut stage = stage(&[
            &[makes(Holder::User, lasts)],
            &[says("get"), gives(user.clone(), 5)],
            &[says("ask"), wants(false, has), effect(tells("yes"))],
        ]);
        let (visit, ear) = enter(&mut stage.room, 2);
        assert_eq!(told(&mut stage, visit, "ask", &ear), [""; 0]);
        stage.say(visit, "get");
        assert_eq!(told(&mut stage, visit, "ask", &ear), ["yes"]);
        assert_eq!(noted(&stage).len(), usize::from(says_so));

        stage.room.apply(Command::Leave(visit));
        let back = Ear::default();
        let again = arrival(2, 9, &back);
        stage.room.apply(Command::Enter(Box::new(again)));
        let heard = told(&mut stage, VisitId::new(9), "ask", &back);
        assert_eq!(!heard.is_empty(), says_so);
    }
}

#[test]
fn what_was_remembered_is_there_again_if_something_still_makes_it() {
    let room = of(Holder::Room, POINTS);
    let compares = Check::Compares {
        what: room.clone(),
        order: Order::Same,
        with: number(41),
        quantifier: Quantifier::All,
    };
    let stacks: &[&[Setup]] = &[
        &[makes(Holder::Room, Lasting::Always)],
        &[says("ask"), wants(false, compares), effect(tells("41"))],
        &[says("more"), changes(room, Operation::Add, 1)],
    ];
    let before = Held {
        since: 0,
        ..had(40, 0, -100)
    };
    let gone = Keeper::Piece(ItemId::new(77));
    let mut stage = reopened(
        stacks,
        &[
            (Keeper::Room, POINTS, before),
            (Keeper::Room, 99, before),
            (gone, POINTS, before),
        ],
    );
    let forgotten = [
        VariableEntry::Lost(Keeper::Room, ItemId::new(99)),
        VariableEntry::Lost(gone, ItemId::new(POINTS)),
    ];
    assert_eq!(noted(&stage), forgotten, "nothing makes them any more");

    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(told(&mut stage, visit, "ask", &ear), [""; 0]);
    stage.say(visit, "more");
    let now = Held {
        since: 0,
        ..had(41, 0, 0)
    };
    assert_eq!(noted(&stage), [kept(Keeper::Room, now)]);
    assert_eq!(told(&mut stage, visit, "ask", &ear), ["41"]);
}

#[test]
fn a_box_shows_what_has_become_of_its_variable() {
    let lamp = of(Holder::Furni, POINTS);
    let mut stage = stage(&[
        &[makes(Holder::Furni, Lasting::Visit)],
        &[says("get"), gives(lamp.clone(), 5)],
        &[says("less"), changes(lamp.clone(), Operation::Subtract, 1)],
        &[says("lose"), effect(Deed::Take(lamp))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut shown = |text: &str| {
        // A box lights up once in half a second.
        stage.ticks(2, &ear);
        stage.say(visit, text);
        let heard = news(&ear).join(" ");
        let words = heard.split(' ');
        let own = words.filter_map(|word| word.strip_prefix("10="));
        own.map(ToOwned::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(
        shown("less"),
        ["4"],
        "it shows even though the lamp has none"
    );
    assert_eq!(shown("get"), ["6"]);
    assert_eq!(shown("less"), ["4"]);
    assert_eq!(shown("less"), ["5"], "the same again looks new");
    assert_eq!(shown("lose"), ["8"]);
    assert_eq!(shown("get"), ["6"]);
}

#[test]
fn a_stack_goes_off_when_a_variable_becomes_what_it_waits_for() {
    let room = of(Holder::Room, POINTS);
    let raised = watches(Holder::Room, POINTS, &[Moments::SET, Moments::RAISED]);
    let same = watches(Holder::Room, POINTS, &[Moments::SET, Moments::SAME]);
    let mut stage = stage(&[
        &[
            makes(Holder::Room, Lasting::Visit),
            says("set"),
            changes(room.clone(), Operation::Set, 7),
        ],
        &[says("less"), changes(room, Operation::Subtract, 1)],
        &[raised, toggles(&[LAMP])],
        &[same, toggles(&[CARPET])],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut lit = |text: &str| {
        stage.ticks(2, &ear);
        stage.say(visit, text);
        let heard = news(&ear).join(" ");
        // The boxes of the last two stacks, which light up when they go off.
        [" 30=", " 40="].map(|own| heard.contains(own))
    };
    assert_eq!(lit("set"), [true, false]);
    assert_eq!(lit("set"), [false, true]);
    assert_eq!(lit("less"), [false, false]);
    assert_eq!(lit("set"), [true, false]);
}

#[test]
fn what_a_stack_does_to_one_number_is_put_together_first() {
    let user = of(Holder::User, POINTS);
    // Whatever order they lie in: it is set, then multiplied, then added to.
    let mut stage = stage(&[
        &[makes(Holder::User, Lasting::Always)],
        &[
            says("go"),
            changes(user.clone(), Operation::Add, 1),
            changes(user.clone(), Operation::Multiply, 10),
            changes(user.clone(), Operation::Set, 4),
        ],
        &[says("get"), gives(user, 100)],
    ]);
    let (visit, _) = enter(&mut stage.room, 2);
    stage.say(visit, "get");
    noted(&stage);
    stage.say(visit, "go");
    assert_eq!(noted(&stage), [kept(USER, had(41, 0, 0))]);
}

#[test]
fn a_message_waits_for_what_the_stack_gives() {
    let user = of(Holder::User, POINTS);
    let got = watches(Holder::User, POINTS, &[Moments::GOT]);
    // The message lies below what gives the variable, and the toggle above both.
    let mut stage = stage(&[
        &[makes(Holder::User, Lasting::Visit)],
        &[
            says("go"),
            effect(tells("done")),
            gives(user, 1),
            toggles(&[LAMP]),
        ],
        &[got, effect(tells("got it"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(told(&mut stage, visit, "go", &ear), ["got it", "done"]);
}

#[test]
fn a_variable_can_be_too_young_or_old_enough() {
    let user = of(Holder::User, POINTS);
    let older = |is_older| {
        Check::Aged(Age {
            what: user.clone(),
            is_older,
            is_since_change: false,
            time: number(2),
            unit: Unit::Seconds,
            quantifier: Quantifier::All,
        })
    };
    let mut stage = stage(&[
        &[makes(Holder::User, Lasting::Visit)],
        &[says("get"), gives(user.clone(), 1)],
        &[says("ask"), wants(false, older(true)), effect(tells("old"))],
        &[
            says("ask"),
            wants(false, older(false)),
            effect(tells("young")),
        ],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "get");
    assert_eq!(told(&mut stage, visit, "ask", &ear), ["young"]);
    stage.ticks(6, &ear);
    assert_eq!(told(&mut stage, visit, "ask", &ear), ["old"]);
}

#[test]
fn whoever_picks_up_a_box_that_remembers_is_asked_first() {
    for (lasts, is_asked) in [(Lasting::Always, true), (Lasting::Visit, false)] {
        let mut stage = stage(&[&[makes(Holder::User, lasts)]]);
        let (owner, ear) = stage.enter_owner();
        let id = ItemId::new(10);
        stage.room.apply(Command::TryPickUp(owner, id));
        let asks = "on a wall: 0, 10 would lose what it knows".to_owned();
        assert_eq!(ear.take().contains(&asks), is_asked, "{lasts:?}");
        if is_asked {
            stage.room.apply(Command::PickUp(owner, id));
            assert!(!ear.take().contains(&asks));
        }
        // It is gone by now.
        stage.room.apply(Command::TryPickUp(owner, id));
        assert_eq!(ear.take(), [""; 0]);
    }
}

#[test]
fn a_box_that_is_taken_away_takes_its_variable_along() {
    let mut stage = reopened(
        &[&[makes(Holder::Furni, Lasting::Always)]],
        &[(Keeper::Piece(ItemId::new(LAMP)), POINTS, had(3, 0, 0))],
    );
    let (owner, _) = stage.enter_owner();
    stage.room.apply(Command::PickUp(owner, ItemId::new(LAMP)));
    let lost = VariableEntry::Lost(Keeper::Piece(ItemId::new(LAMP)), ItemId::new(POINTS));
    assert_eq!(noted(&stage), [lost]);
    stage
        .room
        .apply(Command::PickUp(owner, ItemId::new(POINTS)));
    let gone = VariableEntry::Gone(ItemId::new(POINTS), Holder::Furni);
    assert_eq!(noted(&stage), [gone]);
}

#[test]
fn a_late_effect_still_knows_whose_variable_it_is_about() {
    let user = of(Holder::User, POINTS);
    let late = after(
        2,
        Deed::Give {
            what: user,
            number: number(1),
            replaces: false,
        },
    );
    let floor = vec![
        piece(LAMP, "default", 3, FURNITURE, 0.1),
        piece(CARPET, "default", 1, FURNITURE, 0.0),
    ];
    let mut stage = Stage::around(
        floor,
        &[&[makes(Holder::User, Lasting::Always)], &[says("go"), late]],
    );
    stage.room = stage.room.with_variables([], OPENED);
    let (visit, _) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, at(1, 1));
    noted(&stage);
    stage.say(visit, "go");
    assert_eq!(noted(&stage), []);
    tick(&mut stage.room);
    assert_eq!(noted(&stage), []);
    tick(&mut stage.room);
    tick(&mut stage.room);
    assert_eq!(noted(&stage).len(), 1);
}

#[test]
fn what_late_effects_come_to_counts_as_done_by_whoever_it_is_done_to() {
    let made = [10, 11, 12].map(|_| makes(Holder::User, Lasting::Visit));
    // It hears of the last of three, and so of the third thing that happens and the sixth.
    let watches = watches(Holder::User, 12, &[Moments::SET, Moments::RAISED]);
    let seen = |delay| {
        let adds = |id| {
            let what = of(Holder::User, id);
            let by = number(1);
            after(
                delay,
                Deed::Change {
                    what,
                    operation: Operation::Add,
                    by,
                },
            )
        };
        let all = [says("go"), adds(10), adds(11), adds(12)];
        let gives = [10, 11, 12].map(|id| gives(of(Holder::User, id), 0));
        let begins = [&[says("get")][..], &gives].concat();
        let watch = [watches.clone(), effect(tells("seen"))];
        let mut stage = stage(&[&made, &begins, &all, &watch]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "get");
        stage.ticks(12, &ear);
        stage.say(visit, "go");
        stage.say(visit, "go");
        let later = stage.ticks(4, &ear).concat();
        let heard = news(&ear).into_iter().chain(later);
        heard.filter(|line| line.contains("seen")).count()
    };
    assert_eq!(seen(0), 2, "wired has done it");
    assert_eq!(seen(1), 1, "nobody does more than five things in a second");
}
