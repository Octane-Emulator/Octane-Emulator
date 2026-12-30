//! What boxes make of what there is to know of everything without a box having made a variable of it, and of
//! variables that choose something or say how far it goes.

use std::sync::Arc;

use jiff::tz::TimeZone;
use octane_game::furniture::wired::{
    Check, Deed, Extra, FurniSource, Having, Holder, Lasting, Maker, Moments, Operand, Operation,
    Order, Origins, Picks, Quantifier, Rank, Ranking, Selector, Setup, Sought, Subject, Trigger,
    UserSource, Variable, VariableWatch, Wardrobe,
};
use octane_game::furniture::{FloorItem, Hues};
use octane_game::{
    Command, Entry, Gear, Gesture, GravityRules, Held, ItemId, Keeper, Position, Rights, Settings,
    VisitId, WiredCommand, WiredPass, WiredRules,
};
use octane_runtime::Room as _;

use super::super::stage::{Ear, enter};
use super::{
    CARPET, FURNITURE, LAMP, Stage, after, effect, news, owner, picked, piece, says, tells, wants,
};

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

pub(super) fn has(what: Subject) -> Setup {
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
fn a_hotel_says_how_much_falls_and_when() {
    let falls_after = |gravity| {
        let rules = WiredRules {
            gravity,
            ..WiredRules::default()
        };
        let up = [
            says("up"),
            becomes(fact(Holder::Furni, "@gravity"), 1),
            becomes(fact(Holder::Furni, "@altitude"), 200),
        ];
        let floor = vec![piece(LAMP, "default", 3, FURNITURE, 0.1)];
        let mut stage = Stage::by(rules, floor, &[&up]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "up");
        ear.take();
        let told = stage.ticks(8, &ear);
        told.iter()
            .position(|told| told.iter().any(|line| line.starts_with("1 slides")))
    };
    let usual = GravityRules::default();
    let slow = GravityRules {
        settles_after: 2_000,
        ..usual
    };
    let again = GravityRules {
        looks_again_after: 2_000,
        ..usual
    };
    let nothing = GravityRules { most: 0, ..usual };
    assert_eq!(falls_after(usual), Some(1));
    assert!(falls_after(slow) > Some(2));
    assert!(falls_after(again) > Some(2));
    assert_eq!(falls_after(nothing), None);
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

/// What hears of an effect somebody has on, once a word is said.
fn worn(stage: &mut Stage, visit: VisitId, word: &str, ear: &Ear) -> Vec<String> {
    stage.ticks(4, ear);
    stage.say(visit, word);
    let mut heard = news(ear);
    heard.retain(|line| line.contains("wears") || line.contains("whispers"));
    heard
}

/// A hotel where boxes may have people wear the effects 4 and 5, of which the second is not for everybody.
fn dresses() -> Settings {
    let wardrobe = Wardrobe {
        offered: vec![4, 5],
        ..Wardrobe::default()
    };
    let gear = Gear {
        reserved: [(5, 7)].into(),
        ..Gear::default()
    };
    Settings {
        owner: owner(),
        gear: Arc::new(gear),
        wired: WiredRules {
            wardrobe: Arc::new(wardrobe),
            ..WiredRules::default()
        },
        ..Settings::default()
    }
}

#[test]
fn a_variable_has_people_wear_what_boxes_offer_and_takes_only_that_off() {
    let effect_on = |number| becomes(fact(Holder::User, "@wired_effect"), number);
    let added = effect(Deed::Change {
        what: fact(Holder::User, "@wired_effect"),
        operation: Operation::Add,
        by: number(1),
    });
    let is_on = is(fact(Holder::User, "@wired_effect"), Order::Same, 4);
    let nothing: [&str; 0] = [];

    for (word, change) in [("other", effect_on(6)), ("kept", effect_on(5))] {
        let mut stage = Stage::opened(dresses(), Vec::new(), &[&[says(word), change]]);
        let (visit, ear) = enter(&mut stage.room, 2);
        assert_eq!(worn(&mut stage, visit, word, &ear), nothing, "{word}");
    }

    let stacks: [&[Setup]; 4] = [
        &[says("on"), effect_on(4)],
        &[says("off"), effect_on(0)],
        &[says("more"), added],
        &if_so(is_on),
    ];
    let mut stage = Stage::opened(dresses(), Vec::new(), &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert_eq!(worn(&mut stage, visit, "off", &ear), nothing);
    assert_eq!(worn(&mut stage, visit, "on", &ear), ["0 wears 4"]);
    assert_eq!(worn(&mut stage, visit, "so?", &ear), ["0 whispers yes"]);
    // It can only be put on them, and is no number to reckon with.
    assert_eq!(worn(&mut stage, visit, "more", &ear), nothing);
    // What they put on themselves is not of a box, and is left to them.
    let own = Command::Order(visit, octane_game::Order::Wear(4));
    stage.room.apply(own);
    assert_eq!(worn(&mut stage, visit, "so?", &ear), ["0 whispers yes"]);
    let own = Command::Order(visit, octane_game::Order::Wear(9));
    stage.room.apply(own);
    assert_eq!(worn(&mut stage, visit, "so?", &ear), nothing);
    assert_eq!(worn(&mut stage, visit, "off", &ear), nothing);
    assert_eq!(worn(&mut stage, visit, "on", &ear), ["0 wears 4"]);
    assert_eq!(worn(&mut stage, visit, "off", &ear), ["0 wears 0"]);
}

/// Something that comes in red, in blue and in nearly black.
pub(super) fn colourful(id: i32, at: Position) -> FloorItem {
    let mut piece = piece(id, "recolorable", 1, at, 0.0);
    let definition = Arc::make_mut(&mut piece.item.definition);
    definition.service.colours = vec![[255, 0, 0], [0, 0, 255], [1, 2, 3]];
    piece
}

#[test]
fn furniture_gets_the_colour_nearest_to_the_one_a_variable_asks_for() {
    const COLOUR: &str = "~recolorable_furni.color.rgb";
    let painted = |name: &str, number, before| {
        let paints = becomes(fact(Holder::Furni, name), number);
        let mut lamp = colourful(LAMP, FURNITURE);
        lamp.item.colour = before;
        let mut stage = Stage::around(vec![lamp], &[&[says("go"), paints]]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        let mut told = news(&ear);
        told.retain(|line| line.contains("painted"));
        told
    };
    let nothing: [&str; 0] = [];
    let (red, blue) = (Some([255, 0, 0]), Some([0, 0, 255]));
    assert_eq!(painted(COLOUR, 0x20_10_f0, red), ["1 painted 0,0,255"]);
    assert_eq!(painted(COLOUR, -1, red), ["1 painted 1,2,3"]);
    assert_eq!(painted(COLOUR, 0xf0_0000, red), nothing, "it is that");
    assert_eq!(painted(COLOUR, 0xf0_0000, None), ["1 painted 255,0,0"]);
    // One part of it is another, and the rest as it was: white, if it has been given none.
    let part = |part: &str| format!("{COLOUR}.{part}");
    assert_eq!(painted(&part("red"), 0, red), ["1 painted 1,2,3"]);
    assert_eq!(painted(&part("red"), 300, blue), ["1 painted 255,0,0"]);
    assert_eq!(painted(&part("green"), 10, None), ["1 painted 255,0,0"]);
}

#[test]
fn what_is_on_loan_becomes_another_piece_in_the_colour_a_variable_asks_for() {
    const COLOUR: &str = "~recolorable_furni.color.rgb";
    let chair = |article: i32, id| {
        let mut chair = piece(LAMP, "default", 1, FURNITURE, 0.0);
        chair.item.id = id;
        let definition = Arc::make_mut(&mut chair.item.definition);
        definition.id = article;
        definition.name = format!("chair*{article}");
        chair
    };
    let own = ItemId::new(LAMP);
    let hues = Hues::default();
    let lent = [1, 2].map(|article| chair(article, own).item.definition);
    hues.learn([(1, [255, 0, 0]), (2, [0, 0, 255])].into(), lent);
    let stage = |id, stacks: &[&[Setup]]| {
        let rules = WiredRules {
            hues: hues.clone(),
            ..WiredRules::default()
        };
        Stage::by(rules, vec![chair(1, id)], stacks)
    };
    let loan = ItemId::on_loan(LAMP, 0);
    for (id, becomes_blue) in [(loan, true), (own, false)] {
        let paints = becomes(fact(Holder::Furni, COLOUR), 0x00_00ff);
        let mut stage = stage(id, &[&[says("go"), paints]]);
        let (visit, _ear) = enter(&mut stage.room, 2);
        stage.pages.take_all();
        stage.say(visit, "go");
        let entries = stage.pages.take_all();
        let is_blue = entries.contains(&Entry::Exchanged(id, 2));
        assert_eq!(is_blue, becomes_blue, "{entries:?}");
    }

    // The colour of either is known, and which of them is on loan.
    let so = |id, name: &str, number| {
        let asks = if_so(is(fact(Holder::Furni, name), Order::Same, number));
        is_so(&mut stage(id, &[&asks]))
    };
    for id in [loan, own] {
        assert!(so(id, COLOUR, 0xff_0000));
        assert!(so(id, "@id", id.shown()));
        assert!(so(id, "@type", i32::from(id.is_on_loan())));
    }
}

#[test]
fn a_variable_says_which_colour_something_is_and_nothing_of_all_else() {
    let asked = |lamp: FloorItem, name: &str, number| {
        let colour = fact(Holder::Furni, name);
        let mut stage = Stage::around(vec![lamp], &[&if_so(is(colour, Order::Same, number))]);
        is_so(&mut stage)
    };
    let mut lamp = colourful(LAMP, FURNITURE);
    assert!(asked(
        lamp.clone(),
        "~recolorable_furni.color.rgb",
        0xff_ffff
    ));
    lamp.item.colour = Some([1, 2, 3]);
    assert!(asked(
        lamp.clone(),
        "~recolorable_furni.color.rgb",
        0x01_0203
    ));
    assert!(asked(lamp, "~recolorable_furni.color.rgb.blue", 3));
    let plain = piece(LAMP, "default", 1, FURNITURE, 0.0);
    let mut stage = Stage::around(
        vec![plain],
        &[&if_so(has(fact(
            Holder::Furni,
            "~recolorable_furni.color.rgb",
        )))],
    );
    assert!(!is_so(&mut stage));
}

#[test]
fn a_hundred_pieces_get_another_colour_in_a_second_at_most() {
    let everything = choice(Having {
        of: Holder::Furni,
        variable: Some(Variable::BuiltIn("~recolorable_furni.color.rgb".to_owned())),
        by_number: false,
        order: Order::Same,
        with: number(0),
    });
    let mut all = fact(Holder::Furni, "~recolorable_furni.color.rgb");
    all.furni = Picks {
        source: FurniSource::Selector,
        items: Vec::new(),
    };
    let floor = (100..220).map(|id| colourful(id, FURNITURE)).collect();
    let mut stage = Stage::around(floor, &[&[says("go"), everything, becomes(all, 0)]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let painted = |stage: &mut Stage| {
        stage.say(visit, "go");
        let told = news(&ear);
        told.iter().filter(|line| line.contains("painted")).count()
    };
    assert_eq!(painted(&mut stage), 100);
    stage.ticks(1, &ear);
    assert_eq!(painted(&mut stage), 0);
    stage.ticks(1, &ear);
    assert_eq!(painted(&mut stage), 20, "the rest once the second is over");
}

#[test]
fn whoever_trades_is_said_to_until_they_are_done() {
    let mut stage = Stage::with(&[&if_so(has(fact(Holder::User, "@is_trading")))]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut asked = |is_trading| {
        stage.room.apply(Command::Trade(visit, is_trading));
        news(&ear);
        stage.say(visit, "so?");
        news(&ear).contains(&"0 whispers yes".to_owned())
    };
    assert!(asked(true));
    assert!(!asked(false));
}

/// Gives whoever said something a habbicon, though they may not have it, and even if they hold one up.
fn shows(icon: i32) -> Setup {
    effect(Deed::Give {
        what: fact(Holder::User, "@habbicon"),
        number: number(icon),
        replaces: true,
    })
}

/// Hears of habbicons, and says so when it is about this one.
fn hears_of(icon: i32) -> [Setup; 3] {
    let watch = Setup::Trigger(Trigger::Varied(VariableWatch {
        variable: Some(Variable::BuiltIn("@habbicon".to_owned())),
        holder: Holder::User,
        moments: Moments::of(&[
            (Moments::SET, true),
            (Moments::RAISED, true),
            (Moments::LOWERED, true),
            (Moments::SAME, true),
        ]),
        origins: Origins::ANY,
        ..VariableWatch::default()
    }));
    let is_it = is(fact(Holder::Context, "@event.habbicon"), Order::Same, icon);
    [watch, is_it, effect(tells("it is"))]
}

#[test]
fn a_habbicon_is_held_up_for_six_seconds_and_boxes_hear_of_it() {
    let held = if_so(has(fact(Holder::User, "@habbicon")));
    let mut stage = Stage::with(&[&held, &hears_of(7)]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let hold_up = |stage: &mut Stage, icon| {
        let command = Command::Gesture(visit, Gesture::HoldUp(icon));
        stage.room.apply(command);
        news(&ear)
    };
    let asked = |stage: &mut Stage| {
        stage.say(visit, "so?");
        news(&ear).contains(&"0 whispers yes".to_owned())
    };
    assert!(!asked(&mut stage));
    assert!(hold_up(&mut stage, 7).contains(&"0 whispers it is".to_owned()));
    assert!(asked(&mut stage));
    assert!(!hold_up(&mut stage, 8).contains(&"0 whispers it is".to_owned()));
    stage.ticks(11, &ear);
    assert!(asked(&mut stage), "it is still seen");
    stage.ticks(1, &ear);
    assert!(!asked(&mut stage), "the clients show it no longer");
}

#[test]
fn boxes_have_people_hold_up_habbicons_and_put_them_away() {
    let takes = effect(Deed::Take(fact(Holder::User, "@habbicon")));
    let held = if_so(has(fact(Holder::User, "@habbicon")));
    let mut stage = Stage::with(&[
        &[says("up"), shows(7)],
        &[says("away"), takes],
        &hears_of(7),
        &held,
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut say = |word: &str| {
        stage.say(visit, word);
        news(&ear)
    };
    let yes = "0 whispers yes".to_owned();
    let up = say("up");
    assert!(up.contains(&"0 shows 7".to_owned()), "{up:?}");
    assert!(up.contains(&"0 whispers it is".to_owned()));
    assert!(say("so?").contains(&yes));
    let away = say("away");
    assert!(away.contains(&"0 shows 0".to_owned()), "{away:?}");
    assert!(!away.contains(&"0 whispers it is".to_owned()));
    assert!(!say("so?").contains(&yes));
    let again = say("away");
    assert!(
        !again.iter().any(|line| line.contains("shows")),
        "it is gone"
    );
}
