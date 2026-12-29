//! What boxes make of what there is to know of everything without a box having made a variable of it, and of
//! variables that choose something or say how far it goes.

use jiff::tz::TimeZone;
use polaris_game::furniture::wired::{
    Check, Deed, Extra, FurniSource, Having, Holder, Lasting, Maker, Operand, Operation, Order,
    Picks, Quantifier, Rank, Ranking, Selector, Setup, Sought, Subject, UserSource, Variable,
};
use polaris_game::{
    Command, Entry, Held, ItemId, Keeper, Rights, WiredCommand, WiredPass, WiredRules,
};
use polaris_runtime::Room as _;

use super::super::stage::enter;
use super::{CARPET, LAMP, Stage, after, effect, news, picked, says, tells, wants};

/// What is so of the lamp, or of whoever set the stack off.
pub(super) fn fact(holder: Holder, name: &str) -> Subject {
    Subject {
        cell: None,
        variable: Some(Variable::BuiltIn(name.to_owned())),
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

pub(super) fn becomes(what: Subject, by: i32) -> Setup {
    effect(Deed::Change {
        what,
        operation: Operation::Set,
        by: number(by),
    })
}

pub(super) fn is(what: Subject, order: Order, with: i32) -> Setup {
    wants(
        false,
        Check::Compares {
            what,
            order,
            with: number(with),
            quantifier: Quantifier::default(),
        },
    )
}

fn has(what: Subject) -> Setup {
    wants(
        false,
        Check::Has {
            by_row: false,
            what,
            quantifier: Quantifier::default(),
        },
    )
}

/// Something said, if this is so.
fn if_so(check: Setup) -> [Setup; 3] {
    [says("so?"), check, effect(tells("yes"))]
}

/// Whether what a stack says if something is so is said in a room.
fn is_so(stage: &mut Stage) -> bool {
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "so?");
    news(&ear).contains(&"0 whispers yes".to_owned())
}

/// Chooses furniture that has a variable a box makes.
fn choice(having: Having) -> Setup {
    Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Having(having),
    })
}

/// A room where the lamp and the carpet have this many points each, which the first box counts.
fn with_points(lamp: i32, carpet: i32, rest: &[Setup]) -> Stage {
    let points = Setup::Maker(Maker {
        table: None,
        of: Holder::Furni,
        name: "points".to_owned(),
        has_value: true,
        lasts: Lasting::Always,
    });
    let mut boxes = vec![points, says("go")];
    boxes.extend_from_slice(rest);
    let mut stage = Stage::with(&[&boxes]);
    let kept = [(LAMP, lamp), (CARPET, carpet)].map(|(id, number)| {
        let held = Held {
            number: Some(number),
            since: 0,
            changed: 0,
        };
        (Keeper::Piece(ItemId::new(id)), ItemId::new(10), held)
    });
    stage.room = stage.room.with_variables(kept, 0);
    stage
}

fn points() -> Variable {
    Variable::Made(ItemId::new(10))
}

/// Toggles whatever the selectors have found.
fn toggles_found() -> Setup {
    effect(Deed::Toggle {
        picks: Picks {
            source: FurniSource::Selector,
            items: Vec::new(),
        },
        backwards: false,
    })
}

#[test]
fn furniture_goes_where_its_column_and_its_height_say() {
    let mut stage = Stage::with(&[&[
        says("go"),
        becomes(fact(Holder::Furni, "@position_x"), 3),
        becomes(fact(Holder::Furni, "@state"), 2),
        becomes(fact(Holder::Furni, "@altitude"), 150),
    ]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let told = [
        "1=2 10=1 11=1 12=1 13=1",
        "item 1: 2",
        "1 slides to 3,1 at 1.5 in 500",
        "0 says go",
    ];
    assert_eq!(news(&ear), told, "it is only seen to go up or down");
    let last = stage.pages.take_all().pop();
    assert!(matches!(last, Some(Entry::Changed(record)) if record.state == "2"));
}

#[test]
fn people_go_where_they_are_said_to_be_and_hold_what_they_are_said_to() {
    let mut stage = Stage::with(&[&[
        says("go"),
        becomes(fact(Holder::User, "@position"), 0x0102),
        becomes(fact(Holder::User, "@handitem_id"), 5),
    ]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let told = news(&ear);
    assert!(
        told.contains(&"0 rides to 1,2 at 0.0 in 500".to_owned()),
        "{told:?}"
    );
    assert!(told.contains(&"0 holds 5".to_owned()), "{told:?}");
}

#[test]
fn what_nothing_holds_up_falls_once_it_is_there() {
    let mut stage = Stage::with(&[&[
        says("up"),
        becomes(fact(Holder::Furni, "@gravity"), 1),
        becomes(fact(Holder::Furni, "@altitude"), 200),
    ]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "up");
    assert_eq!(news(&ear)[1], "1 slides to 2,1 at 2.0 in 500");
    let told = stage.ticks(4, &ear);
    let nothing: [&str; 0] = [];
    assert_eq!(told[0], nothing);
    assert_eq!(
        told[1],
        ["1 slides to 2,1 at 0.1 in 373"],
        "onto the carpet"
    );
    assert_eq!(told[2..].concat(), nothing);
}

#[test]
fn an_effect_that_waits_alone_is_told_as_it_goes() {
    let raised = || {
        let by = number(100);
        let what = fact(Holder::Furni, "@altitude");
        let operation = Operation::Set;
        after(
            1,
            Deed::Change {
                what,
                operation,
                by,
            },
        )
    };
    let told = |stack: &[Setup]| {
        let mut stage = Stage::with(&[stack]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        news(&ear);
        stage.ticks(2, &ear).concat()
    };
    assert_eq!(
        told(&[says("go"), raised()]),
        ["1 rolls from 2,1 at 0.1 to 2,1 at 1.0"]
    );
    let two = [says("go"), raised(), after(1, tells("done"))];
    let together = ["1 slides to 2,1 at 1.0 in 500", "0 whispers done"];
    assert_eq!(told(&two), together);
}

#[test]
fn a_selector_finds_what_has_as_many_as_it_asks_for() {
    let found = |by_number, order, with| {
        let having = Having {
            of: Holder::Furni,
            variable: Some(points()),
            by_number,
            order,
            with: number(with),
        };
        let mut stage = with_points(3, 7, &[choice(having), toggles_found()]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        let told = news(&ear);
        [LAMP, CARPET].map(|id| told[0].split(' ').any(|state| state == format!("{id}=1")))
    };
    // The carpet has only one state, and stays as it is.
    assert_eq!(found(true, Order::Below, 5), [true, false]);
    assert_eq!(found(true, Order::Above, 3), [false, false]);
    assert_eq!(found(false, Order::Same, 100), [true, false], "it has some");
}

#[test]
fn an_extra_leaves_the_first_in_the_order_of_a_variable() {
    let left = |rank, most| {
        let all = Setup::Selector(Selector {
            narrows: false,
            inverts: false,
            seeks: Sought::These(vec![ItemId::new(LAMP), ItemId::new(CARPET)]),
        });
        let first = Setup::Extra(Extra::Rank(Ranking {
            of: Holder::Furni,
            variable: Some(points()),
            rank,
            amount: number(most),
        }));
        let mut stage = with_points(3, 7, &[all, first, toggles_found()]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        news(&ear)[0].starts_with("1=1 ")
    };
    assert!(left(Rank::Lowest, 1));
    assert!(!left(Rank::Highest, 1));
    assert!(left(Rank::Highest, 2));
    assert!(!left(Rank::Lowest, 0), "nothing is left at all");
}

#[test]
fn rights_are_given_and_taken_and_the_hotel_is_told() {
    let rights = || fact(Holder::User, "@has_rights");
    let gives = effect(Deed::Give {
        what: rights(),
        number: number(0),
        replaces: true,
    });
    let mut stage = Stage::with(&[
        &[says("in"), gives],
        &[says("out"), effect(Deed::Take(rights()))],
        &if_so(has(rights())),
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut told = |text: &str| {
        stage.say(visit, text);
        news(&ear);
        stage.say(visit, "so?");
        let is_so = news(&ear).contains(&"0 whispers yes".to_owned());
        let entries = stage.pages.take_all().into_iter();
        let entries = entries.filter_map(|entry| match entry {
            Entry::Rights(user, has_rights) => Some((user, has_rights)),
            _ => None,
        });
        (is_so, entries.collect::<Vec<_>>())
    };
    assert_eq!(told("in"), (true, vec![(2, true)]));
    assert_eq!(told("out"), (false, vec![(2, false)]));
}

#[test]
fn whoever_may_say_nothing_is_muted_until_then_but_for_those_with_rights() {
    let muted = || Stage::with(&[&if_so(has(fact(Holder::User, "@is_muted")))]);
    let asked = |until, rights| {
        let mut stage = muted();
        stage.room = stage.room.with_variables([], 1_000_000);
        let (visit, ear) = enter(&mut stage.room, 2);
        let pass = WiredPass::default();
        stage.room.apply(Command::Entitle(visit, rights, pass));
        stage.room.apply(Command::Mute(visit, until));
        stage.say(visit, "so?");
        news(&ear).contains(&"0 whispers yes".to_owned())
    };
    assert!(asked(1_100, Rights::None));
    assert!(!asked(999, Rights::None), "that has been");
    assert!(!asked(1_100, Rights::Given));
}

#[test]
fn boxes_go_by_the_clocks_of_the_place_the_room_is_in() {
    // It is eight in the morning there where nobody has moved the clocks.
    const EIGHT: i64 = 1_800_000_000_000;
    let at_the_hour = |zone: &str, hour| {
        let rules = WiredRules {
            zone: TimeZone::get(zone).unwrap(),
            ..WiredRules::default()
        };
        let now = fact(Holder::Room, "@current_time.hour_of_day");
        let stack = if_so(is(now, Order::Same, hour));
        let mut stage = Stage::by(rules, Vec::new(), &[&stack]);
        stage.room = stage.room.with_variables([], EIGHT);
        stage
    };
    let hour = |zone: &str, hour| is_so(&mut at_the_hour(zone, hour));
    assert!(hour("UTC", 8));
    assert!(hour("Europe/Rome", 9));
    assert!(!hour("Europe/Rome", 8));

    // Its owner may have them go by others from now on.
    let mut stage = at_the_hour("UTC", 9);
    let rome = TimeZone::get("Europe/Rome").unwrap();
    stage.room.apply(WiredCommand::KeepTime(rome).into());
    assert!(is_so(&mut stage));
}
