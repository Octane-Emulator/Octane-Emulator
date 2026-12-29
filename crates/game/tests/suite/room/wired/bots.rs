//! Bots and pets that wired has do something, and what waits for a bot to get somewhere.

use std::sync::Arc;

use polaris_game::furniture::FloorItem;
use polaris_game::furniture::wired::{
    Act, Cast, CastSource, Cue, Deed, Extra, Family, Form, Keyword, Listening, Message, Push,
    Selector, Setup, Signal, Sorts, Sought, Speech, Trigger, UserSource,
};
use polaris_game::room::bot::{BotEntry, BotRules, Lodger, Patter, Serve, Serving, Trade};
use polaris_game::room::pet::Lodging;
use polaris_game::walking::Rules;
use polaris_game::{
    Bot, BotId, Command, Direction, ItemId, Licence, Pocket, Position, Settings, VisitId,
    WiredCommand,
};
use polaris_runtime::Room as _;

use super::super::bots::{bot, standing};
use super::super::pets::{self, pet};
use super::super::stage::{Ear, arrival, at, enter, settle, tick};
use super::{
    CARPET, FURNITURE, LAMP, OWNER, Stage, effect, news, owner, picked, piece, says, tells, toggles,
};

/// The sorts of whom selectors find.
const PETS: i32 = 2;
const BOTS: i32 = 4;

/// A bot that is called something, on a square.
fn called(id: i32, name: &str, at: Position) -> Lodger {
    let bot = Bot {
        name: name.to_owned(),
        ..bot(id)
    };
    standing(bot, at)
}

pub(super) fn robbie(at: Position) -> Lodger {
    called(50, "Robbie", at)
}

fn by_name(name: &str) -> Cast {
    Cast {
        source: CastSource::Named,
        name: name.to_owned(),
    }
}

/// Has the bots of a name do something.
fn has(name: &str, act: Act) -> Setup {
    effect(Deed::Cue(Box::new(Cue {
        cast: by_name(name),
        act,
    })))
}

fn speech(text: &str) -> Speech {
    Speech {
        text: text.to_owned(),
        ..Speech::default()
    }
}

fn aside(text: &str) -> Speech {
    Speech {
        is_other_way: true,
        ..speech(text)
    }
}

const fn finds(seeks: Sought) -> Setup {
    Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks,
    })
}

const fn follows(users: UserSource) -> Act {
    Act::Follow { users, is_on: true }
}

const fn brings(item: i32) -> Act {
    Act::Bring {
        item,
        users: UserSource::Trigger,
    }
}

const ANTENNA: i32 = 5;

fn sends_signal() -> Setup {
    effect(Deed::Signal {
        signal: Signal {
            antennas: picked(&[ANTENNA]),
            ..Signal::default()
        },
        is_negative: false,
    })
}

fn hears_signal() -> Setup {
    Setup::Trigger(Trigger::Signalled(Listening {
        antennas: picked(&[ANTENNA]),
        channel: ANTENNA,
    }))
}

fn with_bots(stage: Stage, bots: Vec<Lodger>) -> Stage {
    Stage {
        room: stage.room.with_bots(bots),
        pages: stage.pages,
    }
}

fn with_pets(stage: Stage, pets: Vec<Lodging>) -> Stage {
    Stage {
        room: stage.room.with_pets(pets),
        pages: stage.pages,
    }
}

/// What a client hears that is about anybody, in words, and nothing about which boxes light up.
fn told(ear: &Ear) -> Vec<String> {
    let mut heard = news(ear);
    heard.retain(|packet| !packet.contains('='));
    heard
}

/// Where a unit is, by what a client has heard of it since this was last asked.
fn whereabouts(ear: &Ear, unit: i32) -> Vec<Position> {
    let mut places = Vec::new();
    for packet in ear.take() {
        for record in packet.split("; ") {
            let place = record.strip_prefix(&format!("{unit} at "));
            let Some((place, _)) = place.and_then(|place| place.split_once(" facing ")) else {
                continue;
            };
            let (x, y) = place.split_once(',').unwrap();
            let place = at(x.parse().unwrap(), y.parse().unwrap());
            if places.last() != Some(&place) {
                places.push(place);
            }
        }
    }
    places
}

/// Lets some cycles go by, and says where a unit has been.
fn way_of(stage: &mut Stage, ear: &Ear, unit: i32, cycles: usize) -> Vec<Position> {
    for _ in 0..cycles {
        tick(&mut stage.room);
    }
    whereabouts(ear, unit)
}

#[test]
fn bots_speak_up_by_their_name() {
    let mut stage = with_bots(
        Stage::with(&[
            &[
                says("go"),
                has("ROBBIE", Act::Speak(speech("%name% greets %username%"))),
                has("nobody", Act::Speak(speech("never"))),
                has("", Act::Speak(speech("never"))),
            ],
            &[says("loud"), has("robbie", Act::Speak(aside("hey")))],
        ]),
        vec![robbie(at(3, 0)), called(51, "Zed", at(2, 0))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(told(&ear), ["0 says Robbie greets user 2", "2 says go"]);
    stage.say(visit, "loud");
    assert_eq!(told(&ear), ["0 shouts hey", "2 says loud"]);
}

#[test]
fn bots_talk_to_somebody_in_front_of_everybody_or_in_their_ear() {
    let users = UserSource::Trigger;
    let mut stage = with_bots(
        Stage::with(&[
            &[says("go"), has("Robbie", Act::Address(speech("hi"), users))],
            &[
                says("psst"),
                has("Robbie", Act::Address(aside("hi"), users)),
            ],
        ]),
        vec![robbie(at(3, 0))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    let (_, other) = enter(&mut stage.room, 3);
    ear.take();
    stage.say(visit, "go");
    let heard = ["0 says user 2: hi", "1 says go"];
    assert_eq!(told(&ear), heard);
    assert_eq!(told(&other), heard);
    stage.say(visit, "psst");
    assert_eq!(told(&ear), ["0 whispers hi", "1 says psst"]);
    assert_eq!(told(&other), ["1 says psst"]);
}

#[test]
fn bots_say_what_somebody_has_in_their_pocket() {
    let says_how_much = Act::Speak(speech("%credits%/%pixels%/%points%"));
    let mut stage = with_bots(
        Stage::with(&[&[says("go"), has("Robbie", says_how_much)]]),
        vec![robbie(at(3, 0))],
    );
    let ear = Ear::default();
    let pocket = Arc::new(Pocket::new(5, 5));
    let mut guest = arrival(2, 2, &ear);
    guest.pocket = Arc::clone(&pocket);
    stage.room.apply(Command::Enter(Box::new(guest)));
    ear.take();

    pocket.count(-1, 70);
    pocket.count(0, 80);
    pocket.count(5, 90);
    stage.say(VisitId::new(2), "go");
    assert_eq!(told(&ear), ["0 says 70/80/90", "1 says go"]);
    pocket.count(-1, 1);
    tick(&mut stage.room);
    stage.say(VisitId::new(2), "go");
    assert_eq!(told(&ear), ["0 says 1/80/90", "1 says go"]);
}

#[test]
fn what_a_bot_says_sets_wired_off_like_anybody_elses_words() {
    let key = |is_hidden, by_owner| {
        Setup::Trigger(Trigger::Says(Keyword {
            key: "tea".to_owned(),
            is_hidden,
            by_owner,
            ..Keyword::default()
        }))
    };
    let heard = |trigger: Setup| {
        let mut stage = with_bots(
            Stage::with(&[
                &[says("go"), has("Robbie", Act::Speak(speech("tea?")))],
                &[trigger, toggles(&[LAMP])],
            ]),
            vec![robbie(at(3, 0))],
        );
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        let heard = news(&ear);
        let is_lit = heard.iter().any(|packet| packet.starts_with("1=1"));
        (is_lit, heard.contains(&"0 says tea?".to_owned()))
    };
    assert_eq!(heard(key(false, false)), (true, true));
    assert_eq!(heard(key(true, false)), (true, false), "it is kept");
    assert_eq!(heard(key(false, true)), (false, true), "it owns nothing");
}

#[test]
fn what_a_bot_says_of_its_own_accord_sets_wired_off_as_well() {
    let chatty = Bot {
        patter: Patter {
            lines: vec!["tea time".to_owned()],
            is_spoken: true,
            is_shuffled: false,
            every: 7,
        },
        ..bot(50)
    };
    let mut stage = with_bots(
        Stage::with(&[&[says("tea"), toggles(&[LAMP])]]),
        vec![standing(chatty, at(3, 0))],
    );
    let (_, ear) = enter(&mut stage.room, 2);
    let heard: Vec<String> = stage.ticks(20, &ear).concat();
    let said = heard.iter().position(|packet| packet == "0 says tea time");
    let lit = heard.iter().position(|packet| packet.starts_with("1=1 "));
    assert!(lit.is_some() && lit < said, "{heard:?}");
}

#[test]
fn bots_are_among_those_that_selectors_find() {
    let cue = Deed::Cue(Box::new(Cue {
        cast: Cast {
            source: CastSource::Among(UserSource::Selector),
            name: "nobody".to_owned(),
        },
        act: Act::Dance(3),
    }));
    let bots = finds(Sought::Sorts(Sorts::of(BOTS)));
    let mut stage = with_bots(
        Stage::with(&[&[says("go"), bots, effect(cue)]]),
        vec![robbie(at(3, 0)), called(51, "Zed", at(2, 0))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(told(&ear), ["0 dances 3", "1 dances 3", "2 says go"]);
}

#[test]
fn bots_walk_to_furniture_and_set_off_what_waits_for_them_there() {
    let arrives = |name: &str| {
        Setup::Trigger(Trigger::BotArrives {
            bots: by_name(name),
            picks: picked(&[LAMP]),
        })
    };
    let mut stage = with_bots(
        Stage::with(&[
            &[says("go"), has("Robbie", Act::Walk(picked(&[LAMP])))],
            &[arrives("robbie"), toggles(&[LAMP])],
            &[arrives("Zed"), toggles(&[CARPET])],
        ]),
        vec![robbie(at(4, 2))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    ear.take();
    let mut lit = None;
    for cycle in 1..=5 {
        tick(&mut stage.room);
        let heard = ear.take();
        assert!(!heard.iter().any(|packet| packet.contains("30=")));
        if heard.iter().any(|packet| packet.starts_with("1=1 ")) {
            assert_eq!(lit.replace(cycle), None, "it goes off once");
        }
    }
    assert_eq!(lit, Some(2), "as it steps onto the lamp");
}

#[test]
fn bots_are_taken_to_furniture() {
    let mut stage = with_bots(
        Stage::with(&[&[says("go"), has("Robbie", Act::Teleport(picked(&[LAMP])))]]),
        vec![robbie(at(4, 2))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(told(&ear), ["0 wears 4", "1 says go"]);
    assert_eq!(way_of(&mut stage, &ear, 0, 6), [at(4, 2), FURNITURE]);
}

#[test]
fn a_bot_brings_somebody_something_and_hands_it_over() {
    let mut stage = with_bots(
        Stage::with(&[&[says("tea"), has("Robbie", brings(27))]]),
        vec![robbie(at(4, 1))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "tea");
    assert_eq!(told(&ear), ["0 holds 27", "1 says tea"]);
    let heard = stage.ticks(8, &ear);
    let holds = |what: &str| {
        heard
            .iter()
            .position(|cycle| cycle.contains(&what.to_owned()))
    };
    let handed = holds("1 holds 27");
    assert!(handed.is_some_and(|cycle| cycle >= 3), "{heard:?}");
    assert_eq!(holds("0 holds 0"), handed, "its own hand is empty then");

    // Next to them it hands it over at once, and nobody has to bring it where there is no bot.
    stage.say(visit, "tea");
    let told_now = told(&ear);
    assert_eq!(
        told_now,
        ["0 holds 27", "1 holds 27", "0 holds 0", "1 says tea"]
    );
    let mut stage = Stage::with(&[&[says("tea"), has("Robbie", brings(27))]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "tea");
    assert_eq!(told(&ear), ["0 holds 27", "0 says tea"]);
}

#[test]
fn a_bot_goes_after_somebody_until_it_is_told_not_to() {
    let stops = Act::Follow {
        users: UserSource::Trigger,
        is_on: false,
    };
    let mut stage = with_bots(
        Stage::with(&[
            &[says("come"), has("Robbie", follows(UserSource::Trigger))],
            &[says("stay"), has("Robbie", stops)],
            &[
                Setup::Trigger(Trigger::BotMeets(by_name("Robbie"))),
                effect(tells("there you are")),
                has(
                    "Robbie",
                    Act::Address(speech("got you"), UserSource::Reached),
                ),
            ],
        ]),
        vec![robbie(at(4, 0))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "come");
    ear.take();
    let heard = stage.ticks(6, &ear).concat();
    let met = |heard: &[String]| {
        let got = heard.iter().filter(|packet| packet.contains("got you"));
        got.count()
    };
    assert_eq!(
        met(&heard),
        1,
        "it says so once, to whom it got to: {heard:?}"
    );

    stage.room.apply(Command::Walk(visit, at(4, 0)));
    let heard = stage.ticks(12, &ear).concat();
    assert!(met(&heard) >= 1, "it has gone after them: {heard:?}");

    stage.say(visit, "stay");
    stage.room.apply(Command::Walk(visit, at(0, 0)));
    ear.take();
    assert_eq!(way_of(&mut stage, &ear, 0, 8), [], "it stays");
}

/// A room whose barkeepers have tea.
fn bar() -> Settings {
    let serving = Serving {
        menu: [Serve {
            word: "tea".to_owned(),
            item: 27,
        }]
        .into(),
        manners: Arc::default(),
        hears: 5,
        hands_over: 2,
        reaches: 1,
    };
    Settings {
        owner: owner(),
        bots: BotRules {
            serving,
            ..BotRules::default()
        },
        ..Settings::default()
    }
}

#[test]
fn a_barkeeper_that_gets_to_somebody_meets_them() {
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let meets = Setup::Trigger(Trigger::BotMeets(by_name("Robbie")));
    let stage = Stage::opened(bar(), vec![lamp], &[&[meets, toggles(&[LAMP])]]);
    let mut barkeeper = robbie(at(4, 2));
    // One that stays where it is hands things over from there, and gets to nobody.
    (barkeeper.bot.trade, barkeeper.bot.roams) = (Trade::Barkeeper, true);
    let mut stage = with_bots(stage, vec![barkeeper]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "tea");
    let heard = stage.ticks(10, &ear).concat();
    let lit = heard.iter().filter(|packet| packet.starts_with("1=1 "));
    assert_eq!(lit.count(), 1, "{heard:?}");
}

#[test]
fn only_the_bots_of_the_owner_change_their_clothes() {
    let other = |id| polaris_game::furniture::Owner {
        id,
        name: "somebody".into(),
    };
    let dresses = |figure: &str| has("Robbie", Act::Dress(figure.to_owned()));
    let mut theirs = robbie(at(3, 0));
    theirs.bot.owner = other(9);
    let bots = vec![theirs, called(51, "Robbie", at(2, 0))];
    let mut stage = with_bots(
        Stage::with(&[
            &[says("go"), dresses("hr-115-42.hd-190-1")],
            &[says("no"), dresses("nonsense")],
        ]),
        bots,
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(
        told(&ear),
        ["bots: 1, first Robbie: at your service", "2 says go"]
    );
    stage.say(visit, "no");
    assert_eq!(told(&ear), ["2 says no"]);
}

#[test]
fn a_bot_dances_until_it_sits_down() {
    let mut stage = with_bots(
        Stage::around(
            vec![chair(at(1, 0))],
            &[
                &[says("dance"), has("Robbie", Act::Dance(2))],
                &[says("sit"), has("Robbie", Act::Walk(picked(&[3])))],
            ],
        ),
        vec![robbie(at(3, 0))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "dance");
    assert_eq!(told(&ear), ["0 dances 2", "1 says dance"]);
    stage.say(visit, "sit");
    ear.take();
    let heard = stage.ticks(4, &ear).concat();
    assert_eq!(heard, ["0 dances 0"]);
}

/// Something to sit on.
fn chair(at: Position) -> FloorItem {
    let mut chair = piece(3, "default", 1, at, 0.0);
    let definition = Arc::make_mut(&mut chair.item.definition);
    (definition.allows_sitting, definition.allows_walking) = (true, false);
    chair
}

/// Somebody clicks a seat that a bot is on already, or somebody else.
#[test]
fn a_seat_with_a_bot_on_it_is_walked_up_to() {
    let mut stage = with_bots(
        Stage::around(vec![chair(at(3, 1))], &[]),
        vec![robbie(at(3, 1))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.room.apply(Command::Walk(visit, at(3, 1)));
    let way = way_of(&mut stage, &ear, 1, 6);
    assert_eq!(way, [at(0, 1), at(1, 1), at(2, 1)]);

    let mut stage = Stage::around(vec![chair(at(3, 1))], &[]);
    let (first, _) = enter(&mut stage.room, 2);
    settle(&mut stage.room, first, at(3, 1));
    let (second, ear) = enter(&mut stage.room, 3);
    stage.room.apply(Command::Walk(second, at(3, 1)));
    assert_eq!(way_of(&mut stage, &ear, 1, 6), [], "a person has it");
}

/// Whoever is in no group is not found by it, and neither is a bot, which cannot be in any.
#[test]
fn bots_are_not_among_those_without_a_group() {
    let outsiders = Setup::Selector(Selector {
        narrows: false,
        inverts: true,
        seeks: Sought::Members {
            is_other: true,
            group: 5,
        },
    });
    let dances = effect(Deed::Cue(Box::new(Cue {
        cast: Cast {
            source: CastSource::Among(UserSource::Selector),
            name: String::new(),
        },
        act: Act::Dance(3),
    })));
    let greets = effect(Deed::Say {
        message: Message {
            text: "outside".to_owned(),
            users: UserSource::Selector,
            ..Message::default()
        },
        is_negative: false,
    });
    let mut stage = with_bots(
        Stage::with(&[&[says("go"), outsiders, dances, greets]]),
        vec![robbie(at(3, 0))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    assert_eq!(told(&ear), ["1 whispers outside", "1 says go"]);
}

#[test]
fn whoever_a_bot_gets_to_can_only_be_meant_beside_a_box_that_waits_for_that() {
    let brings_to = |users| {
        WiredCommand::SetBox(
            VisitId::new(u64::from(OWNER)),
            ItemId::new(11),
            Family::Effect,
            Some(Box::new(Form {
                text: "Robbie".to_owned(),
                numbers: vec![27],
                user_sources: vec![users, 100],
                ..Form::default()
            })),
        )
    };
    let is_taken = |trigger: Setup| {
        let mut stage = Stage::with(&[&[trigger, has("Robbie", brings(1))]]);
        stage.enter_owner();
        stage.pages.take_all();
        stage
            .room
            .apply(brings_to(UserSource::Reached.number()).into());
        !stage.pages.take_all().is_empty()
    };
    assert!(is_taken(Setup::Trigger(Trigger::BotMeets(by_name("Zed")))));
    assert!(!is_taken(says("go")));
}

/// A bot that says something of its own accord after a few seconds, and then not for long.
fn chatty(line: &str, at: Position) -> Lodger {
    let mut chatty = robbie(at);
    chatty.bot.patter = Patter {
        lines: vec![line.to_owned()],
        is_spoken: true,
        is_shuffled: false,
        every: 7,
    };
    chatty
}

#[test]
fn whoever_is_pushed_because_of_what_a_bot_says_has_been_moved_once() {
    let onto = Setup::Trigger(Trigger::WalksOn(picked(&[CARPET])));
    let pushes = effect(Deed::Push {
        users: UserSource::Selector,
        push: Push {
            way: Some(Direction::East),
            spin: None,
        },
    });
    for is_sliding in [true, false] {
        let mut first = vec![says("move"), pushes.clone()];
        first.insert(1, finds(Sought::Sorts(Sorts::of(1))));
        if !is_sliding {
            first.push(Setup::Extra(Extra::Still));
        }
        let mut stage = with_bots(
            Stage::with(&[&first, &[onto.clone(), toggles(&[LAMP])]]),
            vec![chatty("move", at(4, 0))],
        );
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.room.apply(Command::Walk(visit, at(1, 1)));
        let heard = stage.ticks(20, &ear).concat();
        assert!(heard.contains(&"0 says move".to_owned()), "{heard:?}");
        let mut lit = heard;
        lit.retain(|packet| packet.starts_with("1="));
        assert_eq!(lit.len(), 1, "sliding: {is_sliding}, {lit:?}");
    }
}

#[test]
fn what_a_bot_says_of_its_own_accord_is_heard_before_what_its_signals_come_to() {
    let mut stage = with_bots(
        Stage::around(
            vec![piece(ANTENNA, "antenna", 2, at(1, 3), 0.0)],
            &[
                &[says("tea"), sends_signal()],
                &[hears_signal(), has("Zed", Act::Speak(speech("coming")))],
            ],
        ),
        vec![chatty("tea", at(3, 0)), called(51, "Zed", at(2, 0))],
    );
    let (_, ear) = enter(&mut stage.room, 2);
    let mut heard = stage.ticks(20, &ear).concat();
    heard.retain(|packet| packet.contains("says"));
    assert_eq!(heard, ["0 says tea", "1 says coming"]);
}

#[test]
fn a_bot_that_is_put_down_on_something_has_got_there() {
    let arrives = Setup::Trigger(Trigger::BotArrives {
        bots: by_name("Robbie"),
        picks: picked(&[CARPET]),
    });
    let walks_on = Setup::Trigger(Trigger::WalksOn(picked(&[CARPET])));
    let mut stage = Stage::with(&[
        &[arrives, toggles(&[LAMP])],
        &[walks_on, has("Robbie", Act::Dance(1))],
    ]);
    let (visit, ear) = stage.enter_owner();
    let bot = Box::new(robbie(FURNITURE).bot);
    let place = Command::PlaceBot(visit, bot, FURNITURE, Licence::default());
    stage.room.apply(place);
    let heard = news(&ear);
    assert!(heard.iter().any(|packet| packet.starts_with("1=1 ")));
    assert!(heard.contains(&"1 dances 1".to_owned()), "{heard:?}");
}

#[test]
fn where_people_walk_through_one_another_a_seat_with_a_bot_on_it_is_free() {
    let settings = Settings {
        owner: owner(),
        walking: Rules {
            allow_walkthrough: true,
            ..Rules::default()
        },
        ..Settings::default()
    };
    let stage = Stage::opened(settings, vec![chair(at(3, 1))], &[]);
    let mut stage = with_bots(stage, vec![robbie(at(3, 1))]);
    let (first, ear) = enter(&mut stage.room, 2);
    stage.room.apply(Command::Walk(first, at(3, 1)));
    let way = way_of(&mut stage, &ear, 1, 6);
    assert_eq!(way.last(), Some(&at(3, 1)));

    let (second, ear) = enter(&mut stage.room, 3);
    stage.room.apply(Command::Walk(second, at(3, 1)));
    assert_eq!(way_of(&mut stage, &ear, 2, 6), [], "somebody sits there");
}

/// However often it is told to, a bot has no more than five things to bring at once.
#[test]
fn a_bot_brings_a_thing_for_each_time_it_is_told_to_up_to_five() {
    for (times, handed) in [(2, 2), (9, 5)] {
        let boxes: Vec<Setup> = (0..3).map(|_| has("Robbie", brings(27))).collect();
        let stack: Vec<Setup> = [says("tea")].into_iter().chain(boxes).collect();
        let stacks = vec![&stack[..=times.min(3)]; times.div_ceil(3)];
        let mut stage = with_bots(Stage::with(&stacks), vec![robbie(at(4, 1))]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "tea");
        let heard = stage.ticks(12, &ear).concat();
        let count = heard.iter().filter(|packet| *packet == "1 holds 27");
        assert_eq!(count.count(), handed, "{heard:?}");
    }
}

#[test]
fn a_bot_that_has_been_taken_out_brings_nothing_any_more() {
    let mut stage = with_bots(
        Stage::with(&[&[says("tea"), has("Robbie", brings(27))]]),
        vec![robbie(at(4, 1))],
    );
    let (owner, _) = stage.enter_owner();
    settle(&mut stage.room, owner, at(0, 0));
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "tea");
    let licence = Licence::default();
    stage
        .room
        .apply(Command::TakeBot(owner, BotId::new(50), licence));
    let bot = Box::new(robbie(at(1, 1)).bot);
    stage
        .room
        .apply(Command::PlaceBot(owner, bot, at(1, 1), licence));
    ear.take();
    let heard = stage.ticks(8, &ear).concat();
    assert!(
        !heard.iter().any(|packet| packet.contains("holds")),
        "{heard:?}"
    );
}

#[test]
fn a_barkeeper_that_wired_sends_elsewhere_keeps_what_it_is_to_bring() {
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let brings_water = Act::Bring {
        item: 5,
        users: UserSource::Selector,
    };
    let stack = [
        says("water"),
        finds(Sought::Named("user 3".to_owned())),
        has("Robbie", brings_water),
    ];
    let stage = Stage::opened(bar(), vec![lamp], &[&stack]);
    let mut barkeeper = robbie(at(4, 2));
    (barkeeper.bot.trade, barkeeper.bot.roams) = (Trade::Barkeeper, true);
    let mut stage = with_bots(stage, vec![barkeeper]);
    let (other, _) = enter(&mut stage.room, 3);
    settle(&mut stage.room, other, at(2, 0));
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "tea");
    stage.say(visit, "water");
    assert_eq!(
        told(&ear),
        ["2 says tea", "0 holds 27", "0 holds 5", "2 says water"]
    );
    let mut heard = stage.ticks(8, &ear).concat();
    heard.retain(|packet| packet.contains("holds") || packet.contains("says"));
    assert_eq!(heard, ["1 holds 5", "0 holds 0"]);
}

#[test]
fn a_command_is_heard_by_wired_and_by_nobody_else() {
    let mut stage = Stage::with(&[&[says("sit"), toggles(&[LAMP])]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let instruction = WiredCommand::HearCommand(visit, ":sit".to_owned()).into();
    stage.room.apply(instruction);
    assert_eq!(news(&ear), ["1=1 10=1 11=1"]);

    // In an area where nobody may talk it does not hear that, either.
    let mut area = piece(3, "mutearea", 2, at(4, 2), 0.0);
    area.item.state = "state=1;tilesLeft=4;tilesRight=4;tilesFront=4;tilesBack=4;".to_owned();
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.0);
    let stack = [says("sit"), toggles(&[LAMP])];
    let mut stage = Stage::around(vec![lamp, area], &[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let instruction = WiredCommand::HearCommand(visit, ":sit".to_owned()).into();
    stage.room.apply(instruction);
    assert_eq!(news(&ear), [""; 0]);
}

/// A bot that sits down dances no more when the room opens again, either.
#[test]
fn that_a_chair_has_ended_a_dance_is_written_down() {
    let mut stage = with_bots(
        Stage::around(
            vec![chair(at(1, 0))],
            &[
                &[says("dance"), has("Robbie", Act::Dance(2))],
                &[says("sit"), has("Robbie", Act::Walk(picked(&[3])))],
            ],
        ),
        vec![robbie(at(3, 0))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    let dances = |stage: &Stage| -> Vec<i32> {
        let entries = stage.pages.take().into_iter();
        let dances = entries.filter_map(|entry| match entry {
            BotEntry::Changed(lodger) => Some(lodger.bot.dance),
            _ => None,
        });
        dances.collect()
    };
    stage.say(visit, "dance");
    stage.ticks(1, &ear);
    stage.say(visit, "dance");
    assert_eq!(dances(&stage), [2], "nothing is new the second time");
    stage.say(visit, "sit");
    stage.ticks(4, &ear);
    assert_eq!(dances(&stage), [0]);
}

#[test]
fn two_bots_get_to_one_seat_where_they_walk_through_one_another() {
    let settings = Settings {
        owner: owner(),
        walking: Rules {
            allow_walkthrough: true,
            ..Rules::default()
        },
        ..Settings::default()
    };
    let to_it = |name| has(name, Act::Walk(picked(&[3])));
    let stack = [says("sit"), to_it("Robbie"), to_it("Zed")];
    let stage = Stage::opened(settings, vec![chair(at(2, 0))], &[&stack]);
    let bots = vec![robbie(at(1, 0)), called(51, "Zed", at(3, 0))];
    let mut stage = with_bots(stage, bots);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "sit");
    stage.ticks(3, &Ear::default());
    let heard = ear.take().concat();
    for unit in ["0", "1"] {
        assert!(heard.contains(&format!("{unit} at 2,0")), "{unit}: {heard}");
    }
}

fn rex(at: Position) -> Lodging {
    pets::standing(pet(50, 1), at)
}

/// Has the pets of a name walk to the lamp.
fn sends(source: CastSource, name: &str) -> Setup {
    effect(Deed::Cue(Box::new(Cue {
        cast: Cast {
            source,
            name: name.to_owned(),
        },
        act: Act::Roam(picked(&[LAMP])),
    })))
}

#[test]
fn pets_walk_to_furniture_by_their_name_or_as_they_are_found() {
    let found = CastSource::Among(UserSource::Selector);
    let pets = || finds(Sought::Sorts(Sorts::of(PETS)));
    let goes = |stack: &[Setup]| {
        let mut stage = with_pets(Stage::with(&[stack]), vec![rex(at(4, 1))]);
        let (visit, ear) = enter(&mut stage.room, 2);
        stage.say(visit, "go");
        way_of(&mut stage, &ear, 0, 3).last() == Some(&FURNITURE)
    };
    assert!(goes(&[says("go"), sends(CastSource::Named, "rex")]));
    assert!(!goes(&[says("go"), sends(CastSource::Named, "")]));
    assert!(!goes(&[says("go"), sends(CastSource::Named, "Fido")]));
    assert!(goes(&[says("go"), pets(), sends(found, "")]));
    assert!(goes(&[says("go"), pets(), sends(found, "REX")]));
    assert!(!goes(&[says("go"), pets(), sends(found, "Fido")]));
    assert!(!goes(&[says("go"), sends(found, "")]), "nobody is found");
}

#[test]
fn a_pet_goes_next_to_furniture_nobody_can_be_on() {
    let mut block = piece(LAMP, "default", 1, at(2, 1), 0.0);
    Arc::make_mut(&mut block.item.definition).allows_walking = false;
    let stack = [says("go"), sends(CastSource::Named, "Rex")];
    let mut stage = with_pets(Stage::around(vec![block], &[&stack]), vec![rex(at(4, 1))]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let way = way_of(&mut stage, &ear, 0, 2);
    assert_eq!(way.last(), Some(&at(3, 1)), "the nearest side of it");
}

/// The emulator swallows a line that has a stack send a signal, though nothing hides it.
#[test]
fn a_line_that_has_a_signal_sent_is_heard_before_what_comes_of_that() {
    let mut stage = with_bots(
        Stage::around(
            vec![piece(ANTENNA, "antenna", 2, at(1, 3), 0.0)],
            &[
                &[says("go"), has("Robbie", Act::Speak(speech("tea")))],
                &[says("tea"), sends_signal()],
                &[hears_signal(), has("Zed", Act::Speak(speech("coming")))],
            ],
        ),
        vec![robbie(at(3, 0)), called(51, "Zed", at(2, 0))],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "go");
    let heard = ["0 says tea", "2 says go", "1 says coming"];
    assert_eq!(told(&ear), heard);
}
