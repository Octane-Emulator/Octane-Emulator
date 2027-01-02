//! Wired going off, as the clients of the people there see it.

use std::sync::Arc;

use octane_game::furniture::wired::{
    Aspects, Beat, Bounty, BoxKind, Check, Condition, Deed, Delay, Effect, Extra, Family, Form,
    FurniSource, Holder, Keyword, Lasting, Looks, Maker, Matching, Message, Picks, Quantifier,
    Setup, Snapshot, Tally, Trigger, UserSource, Watch,
};
use octane_game::furniture::{Drawing, FloorItem, Kind, Mount, Owner, WallPlace};
use octane_game::{
    Arrangement, Census, Command, Definition, Direction, Entry, Handling, Item, ItemId, Placement,
    Position, Rights, Room, Settings, Sway, VisitId, Voice, WiredCommand, WiredPass, WiredRules,
};
use octane_runtime::Room as _;

mod aliases;
mod boards;
mod bots;
mod chests;
mod clicks;
mod commons;
mod contracts;
mod copying;
mod creator;
mod described;
mod doings;
mod environment_fidelity;
mod facts;
mod finding;
mod games;
mod gauges;
mod habbicons;
mod labels;
mod links;
mod looks;
mod menus;
mod moves;
mod people;
mod persons;
mod places;
mod progress;
mod provisions;
mod pursuits;
mod rankings;
mod riders;
mod scenes;
mod shots;
mod signals;
mod supplies;
mod surroundings;
mod tables;
mod tools;
mod tuning;
mod variables;
mod web;
mod windows;
mod wording;

use super::stage::{Ear, Pages, arrival, at, enter, line, numbered, settle, tick};

const OWNER: u8 = 1;
/// Something else in the room.
const GATE: ItemId = ItemId::new(3);

/// Where the stack lies that most tests are about, and where the furniture stands that it is about.
const STACK: Position = Position::new(4, 0);
const FURNITURE: Position = Position::new(2, 1);

/// The numbers of some of that furniture.
const LAMP: i32 = 1;
const CARPET: i32 = 2;

fn piece(id: i32, kind: &str, states: i32, position: Position, z: f64) -> FloorItem {
    FloorItem {
        item: Item {
            id: ItemId::new(id),
            definition: Arc::new(Definition {
                id: if states == 1 { 1 } else { 2 },
                sprite: 1,
                name: "thing".to_owned(),
                title: format!("Thing {id}"),
                mount: Mount::Floor,
                width: 1,
                length: 1,
                height: 0.1,
                heights: Vec::new(),
                allows_stacking: true,
                allows_walking: true,
                allows_sitting: false,
                allows_lying: false,
                is_invisible: false,
                states,
                kind: Kind::named(kind),
                service: octane_game::furniture::Service::default(),
                drawing: Drawing::default(),
            }),
            owner: owner(),
            borrower: None,
            state: "0".to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: octane_game::furniture::Stage::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        position,
        rotation: Direction::North,
        z,
    }
}

fn owner() -> Owner {
    Owner {
        id: i32::from(OWNER),
        name: "user 1".into(),
    }
}

fn picked(ids: &[i32]) -> Picks {
    Picks {
        source: FurniSource::Picked,
        items: ids.iter().copied().map(ItemId::new).collect(),
    }
}

fn says(key: &str) -> Setup {
    Setup::Trigger(Trigger::Says(Keyword {
        key: key.to_owned(),
        ..Keyword::default()
    }))
}

fn effect(deed: Deed) -> Setup {
    after(0, deed)
}

/// An effect that waits, by the client's number for it.
fn after(delay: i32, deed: Deed) -> Setup {
    Setup::Effect(Effect {
        delay: Delay::of(delay).unwrap(),
        deed,
    })
}

fn toggles(ids: &[i32]) -> Setup {
    effect(toggle(ids))
}

fn toggle(ids: &[i32]) -> Deed {
    Deed::Toggle {
        picks: picked(ids),
        backwards: false,
    }
}

fn tells(text: &str) -> Deed {
    Deed::Say {
        message: Message {
            text: text.to_owned(),
            ..Message::default()
        },
        is_negative: false,
    }
}

/// A box that makes a variable which goes with an occasion, and has a number.
fn makes_for_a_stack() -> Setup {
    Setup::Maker(Maker {
        table: None,
        of: Holder::Context,
        name: "number".to_owned(),
        has_value: true,
        lasts: Lasting::Visit,
    })
}

fn calls(ids: &[i32], is_negative: bool) -> Setup {
    effect(Deed::Call {
        picks: picked(ids),
        is_negative,
    })
}

fn wants(is_negated: bool, check: Check) -> Setup {
    Setup::Condition(Condition { is_negated, check })
}

/// Somebody has to be on the carpet.
fn somebody_on_the_carpet() -> Setup {
    wants(
        false,
        Check::Occupied {
            picks: picked(&[CARPET]),
            quantifier: Quantifier::All,
        },
    )
}

/// The behaviour of a box that is set this way.
fn behaviour(setup: &Setup) -> &'static str {
    match setup.kind() {
        BoxKind::Trigger(_) => match setup {
            Setup::Trigger(Trigger::Says(_)) => "wf_trg_says_something",
            Setup::Trigger(Trigger::WalksOn(_) | Trigger::StepsOn(_)) => "wf_trg_walks_on_furni",
            Setup::Trigger(Trigger::WalksOff(_)) => "wf_trg_walks_off_furni",
            Setup::Trigger(Trigger::Clicks(_)) => "wf_trg_click_furni",
            Setup::Trigger(Trigger::Toggled(_)) => "wf_trg_stuff_state",
            Setup::Trigger(Trigger::Changed(_)) => "wf_trg_state_changed",
            Setup::Trigger(Trigger::Every(..)) => "wf_trg_periodically",
            Setup::Trigger(Trigger::At(..)) => "wf_trg_at_given_time",
            Setup::Trigger(Trigger::Enters(_)) => "wf_trg_enter_room",
            Setup::Trigger(Trigger::Collides) => "wf_trg_collision",
            _ => "wf_trg_leave_room",
        },
        _ => "wf_act_toggle_state",
    }
}

/// A room with a lamp and a carpet on one square, and stacks of boxes set these ways. The boxes of the first
/// have the numbers 10, 11 and so on, those of the second begin with 20.
struct Stage {
    room: Room<Ear>,
    pages: Pages,
}

impl Stage {
    fn with(stacks: &[&[Setup]]) -> Self {
        let lamp = piece(LAMP, "default", 3, FURNITURE, 0.1);
        let carpet = piece(CARPET, "default", 1, FURNITURE, 0.0);
        Self::around(vec![lamp, carpet], stacks)
    }

    /// The same with other furniture.
    fn around(floor: Vec<FloorItem>, stacks: &[&[Setup]]) -> Self {
        Self::by(WiredRules::default(), floor, stacks)
    }

    /// The same where other things hold for wired.
    fn by(wired: WiredRules, floor: Vec<FloorItem>, stacks: &[&[Setup]]) -> Self {
        let settings = Settings {
            owner: owner(),
            wired,
            ..Settings::default()
        };
        Self::opened(settings, floor, stacks)
    }

    /// The same where other things hold altogether.
    fn opened(settings: Settings, floor: Vec<FloorItem>, stacks: &[&[Setup]]) -> Self {
        Self::numbered(1, settings, floor, stacks)
    }

    /// The same in a room with another number.
    fn numbered(
        room: i32,
        settings: Settings,
        mut floor: Vec<FloorItem>,
        stacks: &[&[Setup]],
    ) -> Self {
        let places = [STACK, at(4, 1), at(4, 2), at(3, 2)];
        let mut setups = Vec::new();
        for ((stack, position), first) in stacks.iter().zip(places).zip([10, 20, 30, 40]) {
            for ((setup, id), z) in stack.iter().zip(first..).zip([0.0, 0.5, 1.0, 1.5, 2.0]) {
                let mut laid = piece(id, behaviour(setup), 1, position, z);
                // What a box is by its name does not matter here, but for what it is set to.
                let mut definition = (*laid.item.definition).clone();
                definition.kind.nature = octane_game::furniture::Nature::Wired(Some(setup.kind()));
                laid.item.definition = Arc::new(definition);
                floor.push(laid);
                setups.push((ItemId::new(id), setup.clone()));
            }
        }
        let census = Census::default();
        census.count_people(7);
        census.count_rooms(3);
        let (room, pages) = numbered(room, settings, Arrangement::new(floor, [], false));
        Self {
            room: room.with_wired(setups, Arc::new(census)),
            pages,
        }
    }

    /// Lets the owner in, who then sees to the boxes.
    fn enter_owner(&mut self) -> (VisitId, Ear) {
        let ear = Ear::default();
        let mut arrival = arrival(i32::from(OWNER), u64::from(OWNER), &ear);
        arrival.rights = Rights::Owner;
        arrival.wired = WiredPass {
            may_look: true,
            may_set: Sway::Everything,
            is_unkickable: false,
            bounty: Bounty::Nothing,
            is_testing: false,
            tries_out: false,
            owns_all: false,
        };
        self.room.apply(Command::Enter(Box::new(arrival)));
        ear.take();
        (VisitId::new(u64::from(OWNER)), ear)
    }

    fn say(&mut self, visit: VisitId, text: &str) {
        let line = Box::new(line(Voice::Talk, text));
        self.room.apply(Command::Say(visit, line));
    }

    /// Lets some cycles go by, and gives back what a client hears in each of them that is news.
    fn ticks(&mut self, count: usize, ear: &Ear) -> Vec<Vec<String>> {
        (0..count)
            .map(|_| {
                tick(&mut self.room);
                news(ear)
            })
            .collect()
    }
}

/// What a client has heard, but for heights and for people walking and typing.
fn news(ear: &Ear) -> Vec<String> {
    let is_news = |heard: &String| {
        let is_noise = heard == "heights have changed"
            || heard.contains(" facing ")
            || heard.contains("typing");
        !is_noise
    };
    ear.take().into_iter().filter(is_news).collect()
}

#[test]
fn saying_the_word_turns_the_lamp_on() {
    let mut stage = Stage::with(&[&[says("light"), toggles(&[LAMP])]]);
    let (visit, ear) = enter(&mut stage.room, 2);

    stage.say(visit, "More LIGHT please");
    // Two boxes light up with the lamp, and the line is heard after that.
    let told = ["1=1 10=1 11=1", "0 says More LIGHT please"];
    assert_eq!(news(&ear), told);
    let entered = stage.pages.take_all();
    assert!(
        matches!(&entered[..], [Entry::Changed(record)] if record.state == "1"),
        "{entered:?}"
    );

    stage.say(visit, "dark");
    assert_eq!(news(&ear), ["0 says dark"]);

    // A box lights up or goes out once in a cycle at most, however often it goes off.
    stage.say(visit, "light");
    assert_eq!(news(&ear), ["1=2", "0 says light"]);
    assert_eq!(stage.ticks(1, &ear), [Vec::<String>::new()]);
    stage.say(visit, "light");
    assert_eq!(news(&ear), ["1=0 10=0 11=0", "0 says light"]);
}

#[test]
fn wired_does_not_undo_a_promise() {
    let mut statue = piece(LAMP, "achievement_resolution", 3, FURNITURE, 0.0);
    statue.item.state = "1\tACH_1\tuser 1\t27-12-2026\t0".to_owned();
    let mut stage = Stage::around(vec![statue], &[&[says("go"), toggles(&[LAMP])]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(news(&ear), ["10=1 11=1", "0 says go"]);
    let entered = stage.pages.take_all();
    assert!(entered.is_empty(), "{entered:?}");
}

#[test]
fn nobody_else_hears_a_word_that_is_kept() {
    let key = |matching| {
        Setup::Trigger(Trigger::Says(Keyword {
            key: "abra".to_owned(),
            matching,
            by_owner: true,
            is_hidden: true,
        }))
    };
    let mut stage = Stage::with(&[&[key(Matching::Whole)]]);
    let (owner, own) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    let (guest, other) = enter(&mut stage.room, 2);
    own.take();
    other.take();

    stage.say(owner, "ABRA");
    assert_eq!(news(&own), ["10=1", "0 whispers ABRA"]);
    assert_eq!(news(&other), ["10=1"]);
    stage.say(owner, "abra ");
    assert_eq!(news(&other), ["0 says abra"], "it is not the word alone");
    stage.say(guest, "abra");
    let told = ["0 says abra", "1 says abra"];
    assert_eq!(news(&own), told, "it is not theirs to say");
    other.take();

    let whisper = line(Voice::Whisper(2), "abra");
    stage.room.apply(Command::Say(owner, Box::new(whisper)));
    assert_eq!(news(&other), ["0 whispers abra"]);
}

#[test]
fn walking_over_furniture_sets_off_what_waits_for_it() {
    let on = Setup::Trigger(Trigger::WalksOn(picked(&[CARPET])));
    let off = Setup::Trigger(Trigger::WalksOff(picked(&[CARPET])));
    // The lamp lies on top of the carpet, and whoever walks over it walks over both.
    let mut stage = Stage::with(&[
        &[on, effect(tells("on"))],
        &[off, effect(tells("off, %user%"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.room.apply(Command::Walk(visit, at(3, 1)));

    let heard = stage.ticks(4, &ear);
    let expected: [&[&str]; 4] = [
        &[],
        &["10=1 11=1", "0 whispers on"],
        &["20=1 21=1", "0 whispers off, user 2"],
        &[],
    ];
    assert_eq!(heard, expected);
}

#[test]
fn conditions_say_which_effects_go_off() {
    let otherwise = Deed::Say {
        message: Message {
            text: "nobody there".to_owned(),
            to_everybody: true,
            ..Message::default()
        },
        is_negative: true,
    };
    let mut stage = Stage::with(&[&[
        says("go"),
        somebody_on_the_carpet(),
        toggles(&[LAMP]),
        effect(otherwise),
    ]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(
        news(&ear),
        ["10=1 13=1", "0 whispers nobody there", "0 says go"]
    );

    settle(&mut stage.room, visit, FURNITURE);
    ear.take();
    stage.say(visit, "go");
    assert_eq!(news(&ear), ["1=1 10=0 11=1 12=1", "0 says go"]);
}

#[test]
fn an_extra_can_make_do_with_some_of_the_conditions() {
    let never = || {
        wants(
            false,
            Check::Crowd {
                least: 50,
                most: 60,
                users: UserSource::Trigger,
            },
        )
    };
    let always = || wants(false, Check::Before(1_000));
    let rule = |tally, value, picks| {
        Setup::Extra(Extra::OrEval {
            tally,
            value,
            picks,
        })
    };
    let goes_off = |rule: Setup| {
        let mut stage = Stage::with(&[&[says("go"), never(), always(), rule, toggles(&[LAMP])]]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        news(&ear)[0].starts_with("1=1 ")
    };
    assert!(goes_off(rule(Tally::Some, 1, picked(&[]))));
    assert!(goes_off(rule(Tally::Exactly, 1, picked(&[]))));
    assert!(!goes_off(rule(Tally::All, 1, picked(&[]))));
    assert!(goes_off(rule(Tally::None, 1, picked(&[11]))));
    assert!(
        !goes_off(rule(Tally::Some, 1, picked(&[12]))),
        "those it is not about all have to be met"
    );
}

#[test]
fn time_sets_it_off_again_and_again_or_once() {
    let every = Setup::Trigger(Trigger::Every(Beat::Normal, 1_000));
    let once = Setup::Trigger(Trigger::At(Beat::Normal, 1_500));
    let reset = effect(Deed::ResetTimers);
    let mut stage = Stage::with(&[
        &[every, toggles(&[CARPET])],
        &[once, toggles(&[LAMP])],
        &[says("again"), reset],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let lights_up = |id: &str, heard: Vec<Vec<String>>| -> Vec<bool> {
        let does = |cycle: Vec<String>| cycle.iter().any(|packet| packet.contains(id));
        heard.into_iter().map(does).collect()
    };

    let heard = stage.ticks(6, &ear);
    let every_second = [false, true, false, true, false, true];
    assert_eq!(lights_up("10=", heard.clone()), every_second);
    let once = [false, false, true, false, false, false];
    assert_eq!(lights_up("20=", heard), once);

    stage.say(visit, "again");
    ear.take();
    let heard = stage.ticks(5, &ear);
    let once = [false, false, false, true, false];
    assert_eq!(lights_up("20=", heard.clone()), once);
    let every_second = [true, false, true, false, true];
    assert_eq!(lights_up("10=", heard), every_second);
}

#[test]
fn time_stands_still_for_wired_with_nobody_there() {
    let every = Setup::Trigger(Trigger::Every(Beat::Normal, 500));
    let mut stage = Stage::with(&[&[every, toggles(&[LAMP])]]);
    for _ in 0..5 {
        tick(&mut stage.room);
    }
    assert_eq!(stage.pages.take_all(), []);
    enter(&mut stage.room, 2);
    tick(&mut stage.room);
    assert_eq!(stage.pages.take_all().len(), 1);
}

#[test]
fn effects_wait_as_long_as_they_are_set_to() {
    let mut stage = Stage::with(&[&[
        says("go"),
        after(2, toggle(&[LAMP])),
        after(-100, tells("soon")),
        after(4, tells("late, %user%")),
    ]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(
        news(&ear),
        ["10=1 11=1 12=1 13=1", "0 says go"],
        "what waits lights up at once"
    );
    let expected: [&[&str]; 5] = [
        &["0 whispers soon"],
        &[],
        &["item 1 is 1"],
        &[],
        &["0 whispers late, user 2"],
    ];
    assert_eq!(stage.ticks(5, &ear), expected);

    // Nobody is told anything who has left in the meantime.
    stage.say(visit, "go");
    stage.room.apply(Command::Leave(visit));
    let (_, other) = enter(&mut stage.room, 3);
    let heard = stage.ticks(5, &other).concat();
    assert_eq!(heard, ["item 1 is 2"]);
}

#[test]
fn a_switch_has_wired_stand_still_and_what_waits_waits_on() {
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.1);
    let switch = piece(9, "wf_conf_wired_disable", 2, at(4, 0), 0.0);
    let stack = [says("go"), after(2, toggle(&[LAMP]))];
    let mut stage = Stage::around(vec![lamp, switch], &[&stack]);
    let (visit, ear) = super::building::enter(&mut stage.room, 2, Rights::Given);
    stage.say(visit, "go");
    stage.ticks(1, &ear);

    let switch = || Command::Use(visit, ItemId::new(9));
    stage.room.apply(switch());
    stage.say(visit, "go");
    let heard = stage.ticks(6, &ear).concat();
    assert!(
        !heard.iter().any(|word| word.contains("item 1 ")),
        "{heard:?}"
    );

    stage.room.apply(switch());
    ear.take();
    let expected: [&[&str]; 3] = [&[], &["item 1 is 1"], &[]];
    let heard = stage.ticks(3, &ear);
    assert_eq!(heard, expected, "what was said meanwhile was not heard");
}

#[test]
fn a_stack_calls_others_and_there_is_an_end_to_it() {
    let mut stage = Stage::with(&[
        &[says("go"), calls(&[20], false)],
        &[says("other"), toggles(&[LAMP]), calls(&[10], false)],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    // The trigger that is called does not light up, and each effect goes off once.
    assert_eq!(news(&ear), ["1=1 10=1 21=1 22=1 11=1", "0 says go"]);
}

#[test]
fn calling_otherwise_does_what_would_not_be_done() {
    let mut stage = Stage::with(&[
        &[
            says("go"),
            wants(false, Check::After(1_000)),
            calls(&[20, 30], true),
        ],
        &[says("x"), somebody_on_the_carpet(), toggles(&[LAMP])],
        &[says("x"), effect(tells("without conditions"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let told = "1=1 10=1 22=1 12=1";
    assert_eq!(news(&ear), [told, "0 says go"]);
}

#[test]
fn what_wired_changes_sets_off_wired_and_there_is_an_end_to_that_too() {
    let changed = |ids: &[i32]| {
        Setup::Trigger(Trigger::Changed(Watch {
            only_saved: false,
            source: FurniSource::Picked,
            states: ids
                .iter()
                .map(|&id| (ItemId::new(id), String::new()))
                .collect(),
        }))
    };
    let toggled = Setup::Trigger(Trigger::Toggled(Watch::default()));
    let mut stage = Stage::with(&[
        &[says("go"), toggles(&[LAMP])],
        &[changed(&[LAMP]), toggles(&[LAMP])],
        &[toggled, effect(tells("somebody did that"))],
    ]);
    let (owner, ear) = stage.enter_owner();
    stage.say(owner, "go");
    // Each effect goes off once at a time, so the lamp goes round twice and no further.
    let told = ["1=1 10=1 11=1", "1=2 20=1 21=1", "0 says go"];
    assert_eq!(news(&ear), told, "what comes of it is told by itself");

    stage.ticks(1, &ear);
    stage.room.apply(Command::Use(owner, ItemId::new(LAMP)));
    let heard = news(&ear);
    assert_eq!(heard[0], "item 1 is 0");
    assert_eq!(heard[1], "30=1 31=1", "only for what somebody does");
    assert_eq!(heard[2], "0 whispers somebody did that");
    assert_eq!(heard[3], "1=1 20=0 21=0");
}

#[test]
fn extras_choose_among_the_effects() {
    let deeds = || [tells("one"), tells("two"), tells("three")].map(effect);
    let turns = |extra: Extra| {
        let [one, two, three] = deeds();
        let stack = [says("go"), Setup::Extra(extra), one, two, three];
        let mut stage = Stage::with(&[&stack]);
        let (visit, ear) = enter(&mut stage.room, 2);
        let mut turn = || {
            for _ in 0..3 {
                tick(&mut stage.room);
            }
            ear.take();
            stage.say(visit, "go");
            let heard = news(&ear).into_iter();
            heard
                .filter_map(|line| Some(line.strip_prefix("0 whispers ")?.to_owned()))
                .collect::<Vec<_>>()
        };
        std::array::from_fn::<_, 4, _>(|_| turn())
    };
    assert_eq!(turns(Extra::Unseen), [["one"], ["two"], ["three"], ["one"]]);
    let drawn = turns(Extra::Random { pick: 1, skip: 2 });
    assert!(drawn.iter().all(|turn| turn.len() == 1), "{drawn:?}");
    let [first, second, third, fourth] = &drawn;
    assert!(first != second && second != third && first != third && first == fourth);

    let limited = turns(Extra::Limit {
        times: 1,
        window: 2_500,
    });
    assert_eq!(limited.map(|turn| turn.len()), [3, 0, 3, 0]);
}

#[test]
fn messages_say_who_and_how_many() {
    let to_all = |users| {
        effect(Deed::Say {
            message: Message {
                text: "%user% of %online_count% in %room_count% said $(trigger_text)".to_owned(),
                users,
                to_everybody: true,
                ..Message::default()
            },
            is_negative: false,
        })
    };
    let mut stage = Stage::with(&[&[
        says("hi"),
        to_all(UserSource::Trigger),
        to_all(UserSource::Selector),
    ]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, at(1, 0));
    let (_, other) = enter(&mut stage.room, 3);
    let (deaf, nothing) = {
        settle(&mut stage.room, VisitId::new(3), at(1, 2));
        enter(&mut stage.room, 4)
    };
    let ears = octane_game::Ears {
        ignores_wired: true,
        ..octane_game::Ears::default()
    };
    stage.room.apply(Command::Hear(deaf, Box::new(ears)));
    for ear in [&ear, &other, &nothing] {
        ear.take();
    }

    stage.say(visit, "Hi all");
    let said = "user 2 of 7 in 3 said Hi all";
    assert_eq!(news(&ear)[1], format!("0 whispers {said}"));
    assert_eq!(news(&other)[1], format!("1 whispers {said}"));
    assert_eq!(news(&nothing), ["10=1 11=1 12=1", "0 says Hi all"]);
}

#[test]
fn nobody_is_shown_message_after_message() {
    let messages = ["again", "and again", "once again"];
    let [one, two, three] = messages.map(|text| effect(tells(text)));
    let mut stage = Stage::with(&[&[says("go"), one, two, three]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    for _ in 0..5 {
        stage.say(visit, "go");
    }
    let heard = news(&ear);
    let shown = heard.iter().filter(|line| line.contains("again")).count();
    assert_eq!(shown, 10);
}

#[test]
fn whoever_is_taken_away_glows_and_is_there_in_a_while() {
    let take = |is_fast| {
        effect(Deed::Teleport {
            picks: picked(&[CARPET]),
            users: UserSource::Trigger,
            is_fast,
        })
    };
    let on = Setup::Trigger(Trigger::WalksOn(picked(&[CARPET])));
    let mut stage = Stage::with(&[
        &[says("slow"), take(false)],
        &[says("fast"), take(true)],
        &[on, effect(tells("welcome"))],
    ]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "slow");
    assert_eq!(news(&ear)[0], "0 wears 4");
    let glowing = stage.ticks(7, &ear);
    assert_eq!(glowing[0], [""; 0]);
    assert_eq!(glowing[2], ["30=1 31=1", "0 whispers welcome"]);
    assert_eq!(glowing[5], [""; 0]);
    assert_eq!(glowing[6], ["0 wears 0"]);

    settle(&mut stage.room, visit, at(1, 1));
    ear.take();
    stage.say(visit, "fast");
    let heard = ear.take();
    assert!(heard.contains(&"0 wears 235".to_owned()), "{heard:?}");
    let mut cycle = || {
        tick(&mut stage.room);
        ear.take()
    };
    assert_eq!(cycle()[0], "0 at 1,1 facing 6 /");
    let landed = cycle();
    assert!(landed[0].starts_with("0 at 2,1 "), "{landed:?}");
    assert_eq!(cycle()[0], "0 wears 0");
}

#[test]
fn wired_shows_people_out_but_not_the_owner() {
    let kick = |message: &str| {
        effect(Deed::Kick {
            users: UserSource::Trigger,
            message: message.to_owned(),
        })
    };
    let mut stage = Stage::with(&[&[says("out"), kick("bye")], &[says("off"), kick("")]]);
    let (owner, own) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    own.take();
    stage.say(owner, "out");
    assert_eq!(
        news(&own),
        ["0 whispers I'm the room owner", "10=1 11=1", "0 says out"]
    );

    let (guest, ear) = enter(&mut stage.room, 2);
    stage.say(guest, "out");
    let heard = news(&ear);
    assert_eq!(heard[..2], ["1 whispers bye", "1 wears 4"]);
    let gone = stage.ticks(5, &ear);
    assert_eq!(gone[3], [""; 0]);
    assert_eq!(gone[4], ["hotel view", "left: Kicked"]);

    let (guest, ear) = enter(&mut stage.room, 2);
    stage.say(guest, "off");
    let heard = news(&ear);
    assert_eq!(
        heard[..2],
        ["2 whispers ", "2 wears 4"],
        "or nothing at all"
    );
}

#[test]
fn coming_and_going_are_noticed_by_name() {
    let enters = Setup::Trigger(Trigger::Enters("USER 2".to_owned()));
    let leaves = Setup::Trigger(Trigger::Leaves(String::new()));
    let mut stage = Stage::with(&[
        &[enters, effect(tells("hello"))],
        &[leaves, toggles(&[LAMP])],
    ]);
    let ear = Ear::default();
    let guest = Box::new(arrival(2, 2, &ear));
    stage.room.apply(Command::Enter(guest));
    assert_eq!(ear.take().last().unwrap(), "0 whispers hello");

    let (other, _) = enter(&mut stage.room, 3);
    assert_eq!(news(&ear), ["users: 1"], "nobody has asked after them");
    stage.room.apply(Command::Leave(other));
    assert_eq!(news(&ear), ["1=1 20=1 21=1", "removed 1"]);
}

#[test]
fn clicks_count_whoever_may_use_what_is_clicked() {
    let clicks = Setup::Trigger(Trigger::Clicks(picked(&[LAMP])));
    let mut stage = Stage::with(&[&[clicks, toggles(&[LAMP])]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.room.apply(Command::Use(visit, ItemId::new(LAMP)));
    stage.room.apply(Command::Click(visit, ItemId::new(CARPET)));
    stage.room.apply(Command::Click(visit, ItemId::new(999)));
    assert_eq!(ear.take(), [""; 0]);
    stage.room.apply(Command::Click(visit, ItemId::new(LAMP)));
    assert_eq!(news(&ear), ["1=1 10=1 11=1"]);

    // Nobody sets it off more than five times a second.
    for _ in 0..9 {
        stage.room.apply(Command::Click(visit, ItemId::new(LAMP)));
    }
    assert_eq!(
        news(&ear),
        ["1=2", "1=0", "1=1"],
        "with the one on the carpet"
    );
}

#[test]
fn furniture_is_compared_with_how_it_was() {
    let looks = Looks {
        id: ItemId::new(LAMP),
        state: "1".to_owned(),
        rotation: 0,
        square: (2, 1),
        z: 0.1,
        wall: None,
    };
    let snapshot = |aspects, looks: &Looks| {
        Check::Matches(Snapshot {
            aspects,
            source: FurniSource::Picked,
            quantifier: Quantifier::All,
            looks: vec![looks.clone()],
        })
    };
    let everything = Aspects {
        state: true,
        rotation: true,
        position: true,
        altitude: true,
    };
    let elsewhere = Looks {
        square: (3, 1),
        ..looks.clone()
    };
    let is_met = |is_negated, check: Check, turns: usize| {
        let mut stage = Stage::with(&[
            &[says("lamp"), toggles(&[LAMP])],
            &[says("look"), wants(is_negated, check), effect(tells("so"))],
        ]);
        let (visit, ear) = enter(&mut stage.room, 2);
        for _ in 0..turns {
            stage.say(visit, "lamp");
        }
        ear.take();
        stage.say(visit, "look");
        news(&ear).contains(&"0 whispers so".to_owned())
    };
    assert!(!is_met(false, snapshot(everything, &looks), 0));
    assert!(is_met(false, snapshot(everything, &looks), 1));
    assert!(is_met(true, snapshot(everything, &looks), 0));
    assert!(!is_met(false, snapshot(everything, &elsewhere), 1));
    let only_state = Aspects {
        state: true,
        ..Aspects::default()
    };
    assert!(is_met(false, snapshot(only_state, &elsewhere), 1));
}

#[test]
fn a_form_says_whether_each_step_onto_furniture_counts() {
    let heard = |numbers: Vec<i32>| {
        let mut carpet = piece(CARPET, "default", 1, at(1, 1), 0.0);
        Arc::make_mut(&mut carpet.item.definition).width = 2;
        let on = Setup::Trigger(Trigger::WalksOn(picked(&[CARPET])));
        let mut stage = Stage::around(vec![carpet], &[&[on, effect(tells("on"))]]);
        let (owner, ear) = stage.enter_owner();
        let form = Form {
            numbers,
            picks: vec![CARPET],
            furni_sources: vec![100],
            ..Form::default()
        };
        let form = Some(Box::new(form));
        let set = WiredCommand::SetBox(owner, ItemId::new(10), Family::Trigger, form);
        stage.room.apply(set.into());
        settle(&mut stage.room, owner, at(3, 1));
        let heard = ear.take();
        heard.iter().filter(|line| *line == "0 whispers on").count()
    };
    assert_eq!(heard(vec![1]), 2);
    assert_eq!(heard(vec![0]), 1);
    assert_eq!(heard(vec![]), 1, "a client that does not ask");
}

#[test]
fn boxes_are_opened_and_set_by_those_who_may() {
    let mut stage = Stage::with(&[&[says("light"), toggles(&[LAMP, CARPET])]]);
    let (owner, ear) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    let (guest, other) = enter(&mut stage.room, 2);
    ear.take();
    let [trigger, effect] = [10, 11].map(ItemId::new);

    stage.room.apply(Command::Use(guest, trigger));
    stage
        .room
        .apply(WiredCommand::OpenBox(guest, trigger).into());
    let form = Form {
        keyword: "dark".to_owned(),
        numbers: vec![0, 0, 0],
        ..Form::default()
    };
    let set = |visit, id, family, form: Option<&Form>| {
        WiredCommand::SetBox(visit, id, family, form.cloned().map(Box::new)).into()
    };
    let boxed = Some(&form);
    stage
        .room
        .apply(set(guest, trigger, Family::Trigger, boxed));
    assert_eq!(other.take(), [""; 0]);
    assert_eq!(ear.take(), [""; 0]);

    stage.room.apply(Command::Use(owner, effect));
    assert_eq!(ear.take(), ["box 11 with [1, 2]: "]);
    let lit = stage.ticks(1, &ear);
    assert_eq!(lit, [["11=1"]], "the box they use lights up a little later");
    stage
        .room
        .apply(WiredCommand::OpenBox(owner, trigger).into());
    assert_eq!(
        ear.take(),
        ["box 10 with []: light"],
        "it does not light up"
    );

    stage
        .room
        .apply(set(owner, trigger, Family::Trigger, boxed));
    assert_eq!(ear.take(), ["set"]);
    assert!(
        matches!(&stage.pages.take_all()[..], [Entry::Wired(id, setup)]
            if *id == trigger && matches!(&**setup, Setup::Trigger(Trigger::Says(k)) if k.key == "dark"))
    );
    stage.say(owner, "light");
    assert_eq!(news(&ear), ["0 says light"]);
    stage.say(owner, "dark");
    assert_eq!(news(&ear)[0], "1=1 10=1 11=0");

    stage
        .room
        .apply(set(owner, trigger, Family::Condition, boxed));
    stage.room.apply(set(owner, trigger, Family::Trigger, None));
    stage.room.apply(set(owner, trigger, Family::Extra, boxed));
    let wrong = [
        "not set: Invalid wired trigger settings",
        "not set: Wired effect/extra with item id 10 not found in room",
    ];
    assert_eq!(ear.take(), wrong);
}

#[test]
fn only_a_message_next_to_what_hears_can_quote() {
    let on = Setup::Trigger(Trigger::WalksOn(picked(&[CARPET])));
    let mut stage = Stage::with(&[
        &[says("hi"), effect(tells("yes?"))],
        &[on, effect(tells("off!")), says("later")],
        &[effect(tells("alone"))],
    ]);
    let (owner, ear) = stage.enter_owner();
    let ears = octane_game::Ears {
        ignores_wired: true,
        ..octane_game::Ears::default()
    };
    let mut open = |id| {
        stage
            .room
            .apply(WiredCommand::OpenBox(owner, ItemId::new(id)).into());
        ear.take().remove(0)
    };
    assert_eq!(open(11), "box 11 with []: yes?, and may quote");
    assert_eq!(open(21), "box 21 with []: off!, and may quote");
    assert_eq!(open(30), "box 30 with []: alone");
    stage.room.apply(Command::Hear(owner, Box::new(ears)));
    stage
        .room
        .apply(WiredCommand::OpenBox(owner, ItemId::new(11)).into());
    assert_eq!(ear.take(), ["box 11 with []: yes?, and may quote"]);
}

#[test]
fn what_is_picked_up_is_forgotten() {
    let mut stage = Stage::with(&[&[says("light"), toggles(&[LAMP, CARPET])]]);
    let (owner, ear) = stage.enter_owner();
    let [lamp, trigger, effect] = [LAMP, 10, 11].map(ItemId::new);

    stage.room.apply(Command::PickUp(owner, lamp));
    ear.take();
    stage
        .room
        .apply(WiredCommand::OpenBox(owner, effect).into());
    assert_eq!(ear.take(), ["box 11 with [2]: "]);

    stage.room.apply(Command::PickUp(owner, trigger));
    ear.take();
    stage.say(owner, "light");
    assert_eq!(news(&ear), ["0 says light"]);

    let mut again = piece(10, "wf_trg_says_something", 1, STACK, 0.0).item;
    again.state = "1".to_owned();
    let place = Placement::Floor(at(1, 0), Direction::North);
    stage
        .room
        .apply(Command::Place(owner, Box::new(again), place));
    assert_eq!(news(&ear), ["put down 10", "may open 10"]);
    stage
        .room
        .apply(WiredCommand::OpenBox(owner, trigger).into());
    assert_eq!(ear.take(), ["box 10 with []: "], "nobody has set it");
}

#[test]
fn what_is_put_back_is_still_picked() {
    let on = Setup::Trigger(Trigger::WalksOn(picked(&[CARPET])));
    let mut stage = Stage::with(&[
        &[says("light"), toggles(&[LAMP])],
        &[on, effect(tells("on"))],
    ]);
    let (owner, ear) = stage.enter_owner();
    for (id, states, square) in [(LAMP, 3, at(1, 0)), (CARPET, 1, at(1, 1))] {
        stage.room.apply(Command::PickUp(owner, ItemId::new(id)));
        stage.say(owner, "light");
        ear.take();
        let item = Box::new(piece(id, "default", states, FURNITURE, 0.0).item);
        let place = Placement::Floor(square, Direction::North);
        stage.room.apply(Command::Place(owner, item, place));
        ear.take();
    }
    tick(&mut stage.room);
    ear.take();
    stage.say(owner, "light");
    let told = news(&ear);
    assert!(told[0].starts_with("1="), "{told:?}");
    settle(&mut stage.room, owner, at(1, 1));
    let told = news(&ear);
    assert!(told.contains(&"0 whispers on".to_owned()), "{told:?}");
}

#[test]
fn everybody_who_steps_on_something_at_once_has_a_prize_coming() {
    let carpets = [(CARPET, at(1, 1)), (3, at(2, 1))];
    let floor = carpets.map(|(id, square)| piece(id, "default", 1, square, 0.0));
    let on = Setup::Trigger(Trigger::WalksOn(picked(&[CARPET, 3])));
    let raffle = effect(Deed::Raffle(Box::default()));
    let mut stage = Stage::around(floor.into(), &[&[on, raffle]]);
    let (one, _) = enter(&mut stage.room, 2);
    settle(&mut stage.room, one, at(1, 2));
    let (two, _) = enter(&mut stage.room, 3);
    settle(&mut stage.room, two, at(2, 2));
    stage.pages.take_all();
    stage.room.apply(Command::Walk(one, at(1, 1)));
    stage.room.apply(Command::Walk(two, at(2, 1)));
    let drawing = || {
        let entered = stage.pages.take_all().into_iter();
        let drawing = entered.filter_map(|entry| match entry {
            Entry::Raffled(visit, ..) => Some(visit),
            _ => None,
        });
        drawing.collect::<Vec<_>>()
    };
    let mut drawn = Vec::new();
    for _ in 0..3 {
        tick(&mut stage.room);
        drawn.push(drawing());
    }
    drawn.retain(|now| !now.is_empty());
    assert_eq!(drawn, [[one, two]]);
}

#[test]
fn boxes_hear_of_whoever_uses_something_that_minds_nobody() {
    for (kind, used) in [
        (
            "onewaygate",
            Command::Handle(VisitId::new(2), GATE, Handling::PassThrough),
        ),
        ("onewaygate", Command::Use(VisitId::new(2), GATE)),
        ("cannon", Command::Use(VisitId::new(2), GATE)),
        ("information_terminal", Command::Use(VisitId::new(2), GATE)),
    ] {
        let watch = Watch {
            only_saved: false,
            source: FurniSource::Picked,
            states: vec![(GATE, String::new())],
        };
        let floor = vec![piece(3, kind, 2, at(3, 2), 0.0)];
        let on = Setup::Trigger(Trigger::Changed(watch));
        let mut stage = Stage::around(floor, &[&[on, effect(tells("used"))]]);
        // They are nowhere near, and may do nothing in the room.
        let (_, ear) = enter(&mut stage.room, 2);
        stage.room.apply(used);
        let told = news(&ear);
        assert!(
            told.contains(&"0 whispers used".to_owned()),
            "{kind}: {told:?}"
        );
    }
}

#[test]
fn a_word_puts_the_dimmer_out() {
    let mut stage = Stage::with(&[&[says("dark"), effect(Deed::Dim)]]);
    let (visit, ear) = stage.enter_owner();
    stage.say(visit, "dark");
    assert_eq!(news(&ear), ["10=1 11=1", "0 says dark"], "there is none");

    let mut dimmer = piece(5, "dimmer", 1, FURNITURE, 0.0).item;
    let mut definition = (*dimmer.definition).clone();
    definition.mount = Mount::Wall;
    dimmer.definition = Arc::new(definition);
    let wall = WallPlace::parse(":w=1,1 l=1,1 l").unwrap();
    let place = Placement::Wall(wall);
    stage
        .room
        .apply(Command::Place(visit, Box::new(dimmer), place));
    stage.ticks(1, &ear);
    stage.pages.take_all();

    stage.say(visit, "dark");
    let out = "1,2,2,#000000,255";
    let heard = news(&ear);
    assert!(
        heard.contains(&format!("5 hangs there, {out}")),
        "{heard:?}"
    );
    let entered = stage.pages.take_all();
    assert!(
        matches!(&entered[..], [Entry::Changed(record)] if record.state == out),
        "{entered:?}"
    );
}

#[test]
fn hidden_boxes_go_out_of_sight_and_come_back() {
    let floor = vec![
        piece(LAMP, "default", 1, FURNITURE, 0.0),
        piece(9, "wf_trg_says_something", 1, STACK, 0.0),
    ];
    let settings = Settings::default();
    let (mut room, _) = numbered(1, settings, Arrangement::new(floor, [], false));
    let (_, ear) = enter(&mut room, OWNER);
    ear.take();
    room.apply(Command::HideWired(true));
    assert_eq!(ear.take(), ["picked up 9"], "the lamp stays");
    room.apply(Command::HideWired(false));
    assert_eq!(ear.take(), ["things on the floor"]);
}
