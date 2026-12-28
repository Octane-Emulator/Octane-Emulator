//! What variables are, drawn beside whoever has them.

use std::sync::Arc;

use polaris_game::furniture::wired::{
    Audience, Bound, Deed, Echo, Extra, Gauge, GaugeKind, Holder, Lasting, Maker, Offer, Operand,
    Reference, Setup, SharedId, Subject, Ticks, UserSource, Variable,
};
use polaris_game::{Arrangement, Command, Held, ItemId, Keeper, Loan, VisitId, WiredRules};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, settle};
use super::{LAMP, OWNER, Stage, effect, news, picked, piece, says};

/// The box that makes the variable, and the extra beside it: the first boxes of the first stack.
const POINTS: i32 = 10;
const GAUGE: i32 = 11;

fn makes(of: Holder) -> Setup {
    Setup::Maker(Maker {
        table: None,
        of,
        name: "points".to_owned(),
        has_value: true,
        lasts: Lasting::Shared,
    })
}

fn of(holder: Holder) -> Subject {
    Subject {
        cell: None,
        variable: Some(Variable::Made(ItemId::new(POINTS))),
        holder,
        furni: picked(&[LAMP]),
        users: UserSource::Trigger,
    }
}

fn gives(holder: Holder, number: i32) -> Setup {
    effect(Deed::Give {
        what: of(holder),
        number: Operand {
            number,
            ..Operand::default()
        },
        replaces: true,
    })
}

/// An extra that shows how far something has got to whoever that is for.
fn shows(of: Holder, audience: Audience) -> Setup {
    Setup::Extra(Extra::Gauge(Box::new(Gauge {
        of,
        audience,
        ..Gauge::unset(GaugeKind::Progress)
    })))
}

/// A room where people get points by a word, with an extra that shows them.
fn stage(gauge: Setup) -> Stage {
    Stage::with(&[
        &[makes(Holder::User), gauge],
        &[says("one"), gives(Holder::User, 1)],
        &[says("two"), gives(Holder::User, 2)],
        &[says("none"), effect(Deed::Take(of(Holder::User)))],
    ])
}

/// Two people who are in the room, the first of whom has walked out of the way.
fn two(stage: &mut Stage) -> [(VisitId, Ear); 2] {
    let first = enter(&mut stage.room, 2);
    settle(&mut stage.room, first.0, at(1, 0));
    let second = enter(&mut stage.room, 3);
    stage.ticks(1, &second.1);
    news(&first.1);
    [first, second]
}

/// What a client has been told of what it shows.
fn shown(ear: &Ear) -> Vec<String> {
    let is_shown = |line: &String| line.starts_with("shown") || line.starts_with("gauges");
    news(ear).into_iter().filter(is_shown).collect()
}

#[test]
fn everybody_sees_what_somebody_has_and_is_only_told_what_changes() {
    let mut stage = stage(shows(Holder::User, Audience::Everybody));
    let (first, ear) = enter(&mut stage.room, 2);
    stage.say(first, "one");
    // They are told all of it at once, and nothing more of it.
    assert_eq!(
        shown(&ear),
        [
            "gauges: 11 from 0 to 100",
            "shown anew: new 11|user:10 of 0 is 1"
        ]
    );
    assert_eq!(stage.ticks(2, &ear), [Vec::<String>::new(), Vec::new()]);
    settle(&mut stage.room, first, at(1, 0));

    let (_, other) = enter(&mut stage.room, 3);
    stage.ticks(1, &ear);
    assert_eq!(
        shown(&other),
        [
            "gauges: 11 from 0 to 100",
            "shown anew: new 11|user:10 of 0 is 1"
        ]
    );
    stage.say(first, "two");
    for ear in [&ear, &other] {
        assert_eq!(shown(ear), ["shown: 11|user:10 of 0 is 2"]);
    }
    stage.ticks(1, &ear);
    stage.say(first, "none");
    assert_eq!(shown(&other), ["shown no more: 11|user:10|u|0"]);
}

#[test]
fn what_changes_again_before_the_next_cycle_is_told_in_that() {
    let mut stage = stage(shows(Holder::User, Audience::Everybody));
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.ticks(1, &ear);
    stage.say(visit, "one");
    assert_eq!(shown(&ear), ["shown: new 11|user:10 of 0 is 1"]);
    stage.say(visit, "two");
    assert_eq!(shown(&ear), Vec::<String>::new());
    stage.ticks(1, &Ear::default());
    assert_eq!(shown(&ear), ["shown: 11|user:10 of 0 is 2"]);
}

#[test]
fn somebody_who_leaves_is_shown_no_more() {
    let mut stage = stage(shows(Holder::User, Audience::Everybody));
    let [(first, _), (_, ear)] = two(&mut stage);
    stage.say(first, "one");
    shown(&ear);
    stage.room.apply(Command::Leave(first));
    stage.ticks(1, &Ear::default());
    assert_eq!(shown(&ear), ["shown no more: 11|user:10|u|0"]);
}

#[test]
fn some_is_only_for_whoever_has_it() {
    let mut stage = stage(shows(Holder::User, Audience::Oneself));
    let [(first, own), (_, other)] = two(&mut stage);
    stage.say(first, "one");
    assert_eq!(shown(&own), ["shown: new 11|user:10 of 0 is 1"]);
    assert_eq!(shown(&other), Vec::<String>::new());
}

#[test]
fn some_is_only_for_those_who_have_a_variable_with_some_number() {
    let gauge = Gauge {
        audience: Audience::HavingNumber,
        admits: (Some(ItemId::new(POINTS)), 2),
        ..Gauge::unset(GaugeKind::Health)
    };
    let mut stage = stage(Setup::Extra(Extra::Gauge(Box::new(gauge))));
    let [(first, one), (second, two)] = two(&mut stage);
    stage.say(first, "one");
    stage.ticks(1, &Ear::default());
    stage.say(second, "two");
    stage.ticks(1, &Ear::default());
    assert_eq!(shown(&one), Vec::<String>::new());
    assert_eq!(
        shown(&two),
        ["shown: new 11|user:10 of 0 is 1, new 11|user:10 of 1 is 2"]
    );
}

#[test]
fn an_echo_only_counts_for_what_it_is_for() {
    let column = Variable::BuiltIn("@position_x".to_owned());
    let echo = |of| Setup::Echo(Echo::new(of, "echo".to_owned(), Some(column.clone())));
    let told = |echo: Setup, gauge: Gauge| {
        let mut stage = Stage::with(&[
            &[
                makes(Holder::Furni),
                Setup::Extra(Extra::Gauge(Box::new(gauge))),
                echo,
            ],
            &[says("one"), gives(Holder::Furni, 1)],
        ]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.ticks(1, &ear);
        stage.say(visit, "one");
        shown(&ear)
    };
    let gauge = Gauge {
        of: Holder::Furni,
        audience: Audience::Everybody,
        ..Gauge::unset(GaugeKind::Progress)
    };
    let least = Bound {
        is_variable: true,
        variable: Some(ItemId::new(12)),
        ..gauge.least
    };
    let bounded = Gauge {
        least,
        ..gauge.clone()
    };
    let from_its_column = ["shown: new 11|furni:10 of 1 is 1 from 2 to 100"];
    assert_eq!(told(echo(Holder::Furni), bounded.clone()), from_its_column);
    let without = ["shown: new 11|furni:10 of 1 is 1"];
    assert_eq!(told(echo(Holder::User), bounded), without);

    let having = Gauge {
        audience: Audience::Having,
        admits: (Some(ItemId::new(12)), 0),
        ..gauge
    };
    assert_eq!(told(echo(Holder::User), having.clone()), without);
    assert_eq!(told(echo(Holder::Furni), having), Vec::<String>::new());
}

#[test]
fn nobody_is_shown_more_than_there_is_room_for() {
    let pieces = (100..800).map(|id| piece(id, "default", 1, at(1, 1), 0.0));
    let boxes = [
        makes(Holder::Furni),
        shows(Holder::Furni, Audience::Everybody),
    ];
    let mut stage = Stage::around(pieces.collect(), &[&boxes]);
    let one = Held {
        number: Some(1),
        ..Held::default()
    };
    let kept = (100..800).map(|id| (Keeper::Piece(ItemId::new(id)), ItemId::new(POINTS), one));
    stage.room = stage.room.with_variables(kept, 1_800_000_000_000);
    let ear = Ear::default();
    let guest = arrival(2, 2, &ear);
    stage.room.apply(Command::Enter(Box::new(guest)));
    stage.ticks(1, &Ear::default());
    let told = shown(&ear);
    assert_eq!(told[1].matches("furni:10").count(), 500);
}

#[test]
fn what_furniture_has_is_shown_until_the_extra_is_gone() {
    let mut stage = Stage::with(&[
        &[
            makes(Holder::Furni),
            shows(Holder::Furni, Audience::Oneself),
        ],
        &[says("one"), gives(Holder::Furni, 1)],
    ]);
    let (visit, ear) = stage.enter_owner();
    stage.ticks(1, &ear);
    stage.say(visit, "one");
    assert_eq!(shown(&ear), ["shown: new 11|furni:10 of 1 is 1"]);
    stage.room.apply(Command::PickUp(visit, ItemId::new(GAUGE)));
    stage.ticks(1, &Ear::default());
    assert_eq!(
        shown(&ear),
        ["gauges gone: 11", "shown no more: 11|furni:10|f|1"]
    );
    assert_eq!(stage.ticks(2, &ear), [Vec::<String>::new(), Vec::new()]);
}

#[test]
fn there_is_an_end_to_how_many_a_room_shows() {
    let gauge = || shows(Holder::User, Audience::Everybody);
    let rules = WiredRules {
        gauges: 2,
        ..WiredRules::default()
    };
    let boxes = [makes(Holder::User), gauge(), gauge(), gauge()];
    let mut stage = Stage::by(rules, Vec::new(), &[&boxes]);
    let (_, ear) = enter(&mut stage.room, 2);
    stage.ticks(1, &Ear::default());
    assert_eq!(shown(&ear), ["gauges: 11 from 0 to 100, 12 from 0 to 100"]);
}

/// The room another borrows a variable from, with an extra that goes with it.
const BANK: i32 = 7;
const COINS: i32 = 70;
const GOAL: i32 = 71;

/// What that offers, `shares` being whether what shows the variable goes with it.
fn offer(shares: bool) -> Offer {
    let ticks = Ticks {
        drawings: shares,
        ..Ticks::default()
    };
    let mut gauge = Gauge::unset(GaugeKind::Boss);
    gauge.most.is_variable = true;
    gauge.most.is_of_room = true;
    gauge.most.variable = Some(ItemId::new(GOAL));
    let boxes = [
        (COINS, "wf_var_user", makes(Holder::User)),
        (GOAL, "wf_var_room", makes(Holder::Room)),
        (
            72,
            "wf_xtra_varfx_boss",
            Setup::Extra(Extra::Gauge(Box::new(gauge))),
        ),
        (73, "wf_xtra_var_share", Setup::Extra(Extra::Share(ticks))),
    ];
    let floor = boxes.iter().zip([0.0, 0.5, 1.0, 1.5]);
    let floor = floor.map(|((id, kind, _), z)| piece(*id, kind, 1, at(1, 1), z));
    let arrangement = Arrangement::new(floor.collect::<Vec<_>>(), [], false);
    let setup = |id: ItemId| {
        let mut boxes = boxes.iter();
        let found = boxes.find(|(other, ..)| *other == id.get());
        found.map(|(_, _, setup)| setup)
    };
    let ids = boxes.iter().map(|&(id, ..)| ItemId::new(id));
    Offer::of((BANK, i32::from(OWNER)), ids, &arrangement, setup)
}

/// A room that goes by both of its variables, and by what shows them if it `takes` that.
fn borrower(shares: bool, takes: bool) -> Stage {
    let borrows = |item: i32, holder: Holder| {
        let of = SharedId {
            room: BANK,
            item: ItemId::new(item),
        };
        Setup::Reference(Reference {
            of,
            ..Reference::new(holder, format!("borrowed_{item}"), true)
        })
    };
    let ticks = Ticks {
        drawings: takes,
        ..Ticks::default()
    };
    let import = Setup::Extra(Extra::Import(ticks));
    let boxes = [
        borrows(COINS, Holder::User),
        borrows(GOAL, Holder::Room),
        import,
    ];
    let mut stage = Stage::with(&[&boxes]);
    let has = |item: i32, keeper: Keeper, number: i32| {
        let of = SharedId {
            room: BANK,
            item: ItemId::new(item),
        };
        let held = Held {
            number: Some(number),
            ..Held::default()
        };
        (of, keeper, held)
    };
    let held = vec![
        has(COINS, Keeper::Somebody(2), 5),
        has(GOAL, Keeper::Room, 50),
    ];
    let loan = Loan {
        offers: vec![Arc::new(offer(shares))],
        variables: held.iter().map(|&(of, ..)| of).collect(),
        held,
        tables: Vec::new(),
    };
    stage.room = stage.room.with_loan(loan);
    stage
}

#[test]
fn what_shows_a_variable_goes_with_it_to_another_room() {
    let told = |shares, takes| {
        let mut stage = borrower(shares, takes);
        let ear = Ear::default();
        let guest = arrival(2, 2, &ear);
        stage.room.apply(Command::Enter(Box::new(guest)));
        stage.ticks(1, &Ear::default());
        shown(&ear)
    };
    // It goes by the variable that says how far there is to go as this room knows that.
    assert_eq!(
        told(true, true),
        [
            "gauges: 72 from 0 to 100",
            "shown anew: new 72|user:10 of 0 is 5 from 0 to 50"
        ]
    );
    assert_eq!(told(true, false), Vec::<String>::new());
    assert_eq!(told(false, true), Vec::<String>::new());
}
