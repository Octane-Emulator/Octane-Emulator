//! What conditions ask about people, whom they let by only so often, and what boxes have people wear.

use jiff::tz::TimeZone;
use polaris_game::furniture::wired::{
    Action, Area, Check, Comparison, Costume, Deed, Extra, Family, Form, FurniSource, Keyword,
    Once, PersonCheck, Picks, Quality, Quantifier, Range, Selector, Setup, Sorts, Sought, Style,
    Tally, Trigger, UserSource,
};
use polaris_game::room::bot::{BotEntry, Lesson};
use polaris_game::room::pet::{Grooming, Lodging};
use polaris_game::room::profile::Gender;
use polaris_game::{
    BotId, Command, Direction, Entry, Gear, Gesture, ItemId, Licence, Order, Placement, Settings,
    VisitId, WiredCommand, WiredRules,
};
use polaris_runtime::{Next, Room as _, Tick};

use super::super::bots::{bot, standing};
use super::super::riding::{HORSE, horse};
use super::super::stage::{Ear, Pages, arrival, at, enter, settle, tick};
use super::{
    CARPET, FURNITURE, LAMP, Stage, calls, effect, news, owner, picked, piece, says, tells,
    toggles, wants,
};

/// The sort of bots, for a selector.
const BOTS: i32 = 4;

/// A condition about whoever set the trigger off.
fn asks(is_negated: bool, what: Quality) -> Setup {
    let check = PersonCheck::Is {
        what,
        users: UserSource::Trigger,
        quantifier: Quantifier::All,
    };
    wants(is_negated, Check::Person(Box::new(check)))
}

fn lets_by(once: Once) -> Setup {
    wants(false, Check::Person(Box::new(PersonCheck::Once(once))))
}

fn whispers(text: &str) -> Setup {
    effect(tells(text))
}

/// What somebody reads.
fn whispered(ear: &Ear) -> Vec<String> {
    let mut heard = news(ear);
    heard.retain(|line| line.contains("whispers"));
    heard
}

/// A room with stacks in it, and somebody who has just come in.
fn with(stacks: &[&[Setup]]) -> (Stage, VisitId, Ear) {
    let mut stage = Stage::with(stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    (stage, visit, ear)
}

/// How many times something is whispered once somebody has said a word.
fn say(stage: &mut Stage, visit: VisitId, word: &str, ear: &Ear) -> usize {
    ear.take();
    stage.say(visit, word);
    whispered(ear).len()
}

/// Those whom the boxes have let by, as they were written down last.
fn passed(pages: &Pages) -> Vec<Once> {
    let entered = pages.take_all().into_iter();
    let boxes = entered.filter_map(|entry| match entry {
        Entry::Wired(_, setup) => Some(*setup),
        _ => None,
    });
    let once = boxes.filter_map(|setup| match setup {
        Setup::Condition(condition) => match condition.check {
            Check::Person(check) => match *check {
                PersonCheck::Once(once) => Some(once),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    });
    once.collect()
}

#[test]
fn a_gesture_sets_boxes_off_that_wait_for_it() {
    let waits = Setup::Trigger(Trigger::Acts(Action::Sign(Some(4))));
    let any = Setup::Trigger(Trigger::Acts(Action::Dance(None)));
    let (mut stage, visit, ear) = with(&[&[waits, whispers("four")], &[any, whispers("dance")]]);
    let mut heard = |gesture| {
        stage.room.apply(Command::Gesture(visit, gesture));
        whispered(&ear)
    };
    assert_eq!(heard(Gesture::Sign(5)), [""; 0]);
    assert_eq!(heard(Gesture::Sign(4)), ["0 whispers four"]);
    assert_eq!(heard(Gesture::Dance(1)), ["0 whispers dance"]);
    // It hears of that once more, though nobody sees anything new.
    assert_eq!(heard(Gesture::Dance(1)), ["0 whispers dance"]);
    assert_eq!(heard(Gesture::Dance(0)), [""; 0]);
}

#[test]
fn getting_up_from_a_chair_sets_them_off_too() {
    let sits = Setup::Trigger(Trigger::Acts(Action::Sit));
    let stands = Setup::Trigger(Trigger::Acts(Action::Stand));
    let mut chair = piece(LAMP, "default", 1, FURNITURE, 0.0);
    std::sync::Arc::make_mut(&mut chair.item.definition).allows_sitting = true;
    let mut stage = Stage::around(
        vec![chair],
        &[&[sits, whispers("sits")], &[stands, whispers("stands")]],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, FURNITURE);
    assert_eq!(whispered(&ear), ["0 whispers sits"]);
    settle(&mut stage.room, visit, at(1, 1));
    assert_eq!(whispered(&ear), ["0 whispers stands"]);
}

#[test]
fn a_kiss_is_only_seen_while_it_is_blown() {
    let kisses = asks(false, Quality::Does(Action::Kiss));
    let acts = Setup::Trigger(Trigger::Acts(Action::Kiss));
    let mut stage = Stage::with(&[
        &[acts, kisses.clone(), whispers("then")],
        &[says("k"), kisses, whispers("later")],
    ]);
    let ear = Ear::default();
    let mut member = arrival(2, 2, &ear);
    member.keys.is_in_club = true;
    stage.room.apply(Command::Enter(Box::new(member)));
    let visit = VisitId::new(2);
    ear.take();
    stage.room.apply(Command::Gesture(visit, Gesture::Act(2)));
    assert_eq!(whispered(&ear), ["0 whispers then"]);
    assert_eq!(say(&mut stage, visit, "k", &ear), 0);
}

#[test]
fn a_wave_is_seen_for_two_seconds() {
    let waves = asks(false, Quality::Does(Action::Wave));
    let (mut stage, visit, ear) = with(&[&[says("w"), waves, whispers("waves")]]);
    assert_eq!(say(&mut stage, visit, "w", &ear), 0);
    stage.room.apply(Command::Gesture(visit, Gesture::Act(1)));
    for seen in [1, 1, 1, 1, 0] {
        assert_eq!(say(&mut stage, visit, "w", &ear), seen);
        tick(&mut stage.room);
    }
}

#[test]
fn a_selector_finds_whoever_has_just_waved() {
    let finds = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Doing(Action::Wave),
    });
    let mut says_it = tells("waved");
    if let Deed::Say { message, .. } = &mut says_it {
        message.users = UserSource::Selector;
    }
    let (mut stage, visit, ear) = with(&[&[says("w"), finds, effect(says_it)]]);
    settle(&mut stage.room, visit, at(1, 1));
    let (other, _) = enter(&mut stage.room, 3);
    assert_eq!(say(&mut stage, other, "w", &ear), 0);
    stage.room.apply(Command::Gesture(visit, Gesture::Act(1)));
    assert_eq!(say(&mut stage, other, "w", &ear), 1);
}

#[test]
fn a_selector_finds_whoever_blows_a_kiss_or_laughs_only_then() {
    for (action, number) in [(Action::Kiss, 2), (Action::Laugh, 3)] {
        let finds = || {
            Setup::Selector(Selector {
                narrows: false,
                inverts: false,
                seeks: Sought::Doing(action),
            })
        };
        let whispers = |text| {
            let mut deed = tells(text);
            if let Deed::Say { message, .. } = &mut deed {
                message.users = UserSource::Selector;
            }
            effect(deed)
        };
        let acts = Setup::Trigger(Trigger::Acts(action));
        let mut stage = Stage::with(&[
            &[acts, finds(), whispers("then")],
            &[says("later"), finds(), whispers("later")],
        ]);
        let (_, other) = enter(&mut stage.room, 3);
        let ear = Ear::default();
        let mut member = arrival(2, 2, &ear);
        member.keys.is_in_club = true;
        stage.room.apply(Command::Enter(Box::new(member)));
        let visit = VisitId::new(2);
        ear.take();
        stage
            .room
            .apply(Command::Gesture(visit, Gesture::Act(number)));
        assert_eq!(whispered(&ear), ["1 whispers then"], "{action:?}");
        assert_eq!(whispered(&other), [""; 0], "it is not them who did it");
        assert_eq!(say(&mut stage, visit, "later", &ear), 0, "{action:?}");
    }
}

#[test]
fn how_far_somebody_is_goes_by_the_trigger_and_not_by_the_condition() {
    let near = asks(
        false,
        Quality::Near(Range {
            comparison: Comparison::Equal,
            hundredths: 200,
        }),
    );
    // The stack that is called has a trigger of its own, two squares further down than the first.
    let (mut stage, visit, ear) = with(&[
        &[says("near"), near.clone(), whispers("near")],
        &[says("call"), calls(&[30], false)],
        &[says("nothing"), near, whispers("called")],
    ]);
    settle(&mut stage.room, visit, at(4, 2));
    assert_eq!(say(&mut stage, visit, "near", &ear), 1);
    assert_eq!(say(&mut stage, visit, "call", &ear), 1);
    settle(&mut stage.room, visit, at(2, 2));
    assert_eq!(say(&mut stage, visit, "near", &ear), 0);
    assert_eq!(say(&mut stage, visit, "call", &ear), 1);
}

#[test]
fn everybody_waits_for_themselves_until_they_are_let_by_again() {
    let rests = lets_by(Once::Rested(2));
    let (mut stage, visit, ear) = with(&[&[says("go"), rests, whispers("gone")]]);
    settle(&mut stage.room, visit, at(1, 1));
    let (other, other_ear) = enter(&mut stage.room, 3);
    assert_eq!(say(&mut stage, visit, "go", &ear), 1);
    assert_eq!(say(&mut stage, visit, "go", &ear), 0);
    assert_eq!(say(&mut stage, other, "go", &other_ear), 1);
    stage.ticks(3, &ear);
    assert_eq!(say(&mut stage, visit, "go", &ear), 0);
    stage.ticks(1, &ear);
    assert_eq!(say(&mut stage, visit, "go", &ear), 1);
    // Nobody has to know once the room is closed.
    stage.ticks(30, &ear);
    assert_eq!(passed(&stage.pages), []);
}

#[test]
fn setting_such_a_box_again_lets_everybody_by() {
    let (mut stage, visit, ear) = with(&[
        &[says("rest"), lets_by(Once::Rested(100)), whispers("gone")],
        &[
            says("first"),
            lets_by(Once::First(Vec::new())),
            whispers("gone"),
        ],
    ]);
    settle(&mut stage.room, visit, at(1, 1));
    let (owner, _) = stage.enter_owner();
    for (word, id, again) in [("rest", 11, 1), ("first", 21, 0)] {
        assert_eq!(say(&mut stage, visit, word, &ear), 1);
        let form = Form {
            numbers: vec![100],
            ..Form::default()
        };
        let form = Some(Box::new(form));
        let set = WiredCommand::SetBox(owner, ItemId::new(id), Family::Condition, form);
        stage.room.apply(set.into());
        assert_eq!(say(&mut stage, visit, word, &ear), again, "{word}");
    }
    // Those who have been are written down with the box whenever it is set.
    assert_eq!(
        passed(&stage.pages),
        [Once::Rested(100), Once::First(vec![2])]
    );
}

#[test]
fn whoever_has_been_is_remembered_and_written_down_soon() {
    let first = lets_by(Once::First(vec![3, 9]));
    let (mut stage, visit, ear) = with(&[&[says("go"), first, whispers("gone")]]);
    settle(&mut stage.room, visit, at(1, 1));
    let (other, other_ear) = enter(&mut stage.room, 3);
    assert_eq!(say(&mut stage, other, "go", &other_ear), 0);
    assert_eq!(say(&mut stage, visit, "go", &ear), 1);
    assert_eq!(say(&mut stage, visit, "go", &ear), 0);
    tick(&mut stage.room);
    assert_eq!(passed(&stage.pages), [Once::First(vec![3, 9, 2])]);
    stage.ticks(30, &ear);
    assert_eq!(passed(&stage.pages), []);
}

#[test]
fn what_is_not_written_down_yet_is_when_the_room_closes() {
    let first = lets_by(Once::First(Vec::new()));
    let (mut stage, visit, ear) = with(&[&[says("go"), first, whispers("gone")]]);
    say(&mut stage, visit, "go", &ear);
    tick(&mut stage.room);
    settle(&mut stage.room, visit, at(1, 1));
    let (other, _) = enter(&mut stage.room, 3);
    say(&mut stage, other, "go", &ear);
    stage.pages.take_all();
    for visit in [visit, other] {
        stage.room.apply(Command::Leave(visit));
    }
    let closes = stage.room.tick(Tick {
        count: 0,
        skipped: 100,
    });
    assert_eq!(closes, Next::Close);
    let Stage { room, pages } = stage;
    drop(room);
    assert_eq!(passed(&pages).last(), Some(&Once::First(vec![2, 3])));
}

#[test]
fn what_is_not_written_down_yet_is_when_the_room_is_taken_away() {
    let first = lets_by(Once::First(Vec::new()));
    let (mut stage, visit, ear) = with(&[&[says("go"), first, whispers("gone")]]);
    settle(&mut stage.room, visit, at(1, 1));
    let (other, _) = enter(&mut stage.room, 3);
    say(&mut stage, visit, "go", &ear);
    tick(&mut stage.room);
    assert_eq!(passed(&stage.pages), [Once::First(vec![2])]);
    say(&mut stage, other, "go", &ear);
    tick(&mut stage.room);
    assert_eq!(passed(&stage.pages), []);
    let Stage { room, pages } = stage;
    drop(room);
    assert_eq!(passed(&pages), [Once::First(vec![2, 3])]);
}

#[test]
fn a_day_begins_where_the_room_is() {
    // Half a minute before midnight, an hour ahead of where the days are counted from.
    let opened = (20_000 * 24 * 60 * 60 - 60 * 60 - 30) * 1_000;
    let rules = WiredRules {
        zone: TimeZone::fixed(jiff::tz::offset(1)),
        ..WiredRules::default()
    };
    let daily = lets_by(Once::Daily(vec![(3, 19_999), (4, 20_005)]));
    let floor = vec![piece(LAMP, "default", 3, FURNITURE, 0.0)];
    let Stage { room, pages } = Stage::by(rules, floor, &[&[says("go"), daily, whispers("gone")]]);
    let room = room.with_variables([], opened);
    let mut stage = Stage { room, pages };
    let (three, ear) = enter(&mut stage.room, 3);
    assert_eq!(say(&mut stage, three, "go", &ear), 0);
    settle(&mut stage.room, three, at(1, 1));
    // Any other day will do, even one that is still to come.
    let (four, other) = enter(&mut stage.room, 4);
    assert_eq!(say(&mut stage, four, "go", &other), 1);
    stage.ticks(60, &ear);
    assert_eq!(say(&mut stage, three, "go", &ear), 1);
    assert_eq!(say(&mut stage, three, "go", &ear), 0);
    stage.ticks(20, &ear);
    let last = passed(&stage.pages).pop();
    assert_eq!(last, Some(Once::Daily(vec![(4, 19_999), (3, 20_000)])));
}

#[test]
fn a_stack_that_does_nothing_lets_nobody_by() {
    let first = || lets_by(Once::First(Vec::new()));
    let women = asks(false, Quality::Gender(Gender::Male));
    let either = Setup::Extra(Extra::OrEval {
        tally: Tally::Some,
        value: 1,
        picks: Picks::default(),
    });
    let (mut stage, visit, ear) = with(&[
        &[says("both"), first(), women.clone(), whispers("gone")],
        &[says("either"), first(), women, either, whispers("gone")],
        &[says("call"), calls(&[40], true)],
        &[says("called"), first(), whispers("gone")],
    ]);
    // The other condition is not met, and with that nothing happens.
    assert_eq!(say(&mut stage, visit, "both", &ear), 0);
    // Where one is enough, the one that is met has let them by.
    assert_eq!(say(&mut stage, visit, "either", &ear), 1);
    assert_eq!(say(&mut stage, visit, "either", &ear), 0);
    tick(&mut stage.room);
    assert_eq!(passed(&stage.pages), [Once::First(vec![2])]);
    // What is called because something is not so finds that it is, and lets nobody by for that.
    assert_eq!(say(&mut stage, visit, "call", &ear), 0);
    assert_eq!(say(&mut stage, visit, "called", &ear), 1);
}

#[test]
fn keeping_a_line_from_being_heard_is_something_to_do_as_well() {
    let hides = Setup::Trigger(Trigger::Says(Keyword {
        key: "psst".to_owned(),
        is_hidden: true,
        ..Keyword::default()
    }));
    let first = lets_by(Once::First(Vec::new()));
    let (mut stage, visit, _) = with(&[&[hides, first]]);
    settle(&mut stage.room, visit, at(1, 1));
    let (other, ear) = enter(&mut stage.room, 3);
    let mut heard = |visit| {
        ear.take();
        stage.say(visit, "psst");
        let mut heard = news(&ear);
        heard.retain(|line| line.contains("psst"));
        heard
    };
    assert_eq!(heard(visit), [""; 0]);
    assert_eq!(heard(visit), ["0 says psst"]);
    assert_eq!(heard(other), ["1 whispers psst"], "they still hear it");
    assert_eq!(heard(other), ["1 says psst"]);
    tick(&mut stage.room);
    assert_eq!(passed(&stage.pages), [Once::First(vec![2, 3])]);
}

#[test]
fn a_bot_is_never_let_by() {
    let lets = [
        Once::First(Vec::new()),
        Once::Daily(Vec::new()),
        Once::Rested(1),
    ];
    for once in lets.map(Some).into_iter().chain([None]) {
        let mut stack = vec![Setup::Trigger(Trigger::WalksOn(picked(&[CARPET])))];
        stack.extend(once.clone().map(lets_by));
        stack.push(toggles(&[LAMP]));
        let mut stage = Stage::with(&[&stack]);
        let (owner, ear) = stage.enter_owner();
        let bot = Box::new(bot(50));
        let place = Command::PlaceBot(owner, bot, FURNITURE, Licence::default());
        stage.room.apply(place);
        let is_lit = news(&ear).iter().any(|line| line.starts_with("1=1 "));
        assert_eq!(is_lit, once.is_none(), "{once:?}");
        stage.ticks(1, &ear);
        assert_eq!(passed(&stage.pages), []);
    }
}

#[test]
fn nobody_is_never_let_by() {
    let first = lets_by(Once::First(Vec::new()));
    let time = Setup::Trigger(Trigger::Every(
        polaris_game::furniture::wired::Beat::Normal,
        500,
    ));
    let mut stage = Stage::with(&[&[time, first, toggles(&[LAMP])]]);
    let (_, ear) = enter(&mut stage.room, 2);
    let told = stage.ticks(3, &ear).concat();
    assert!(!told.iter().any(|line| line.contains("1=")), "{told:?}");
}

#[test]
fn a_tag_is_seen_by_all_and_written_down() {
    let gives = |tag: &str, is_taken| {
        effect(Deed::Style(Box::new(Style::Tag {
            tag: tag.to_owned(),
            users: UserSource::Trigger,
            is_taken,
        })))
    };
    let (mut stage, visit, ear) = with(&[
        &[says("get"), gives("one; Two", false)],
        &[says("lose"), gives("TWO", true)],
        &[
            says("has"),
            asks(false, Quality::Tagged("two".to_owned())),
            whispers("has it"),
        ],
    ]);
    let mut tags = |word: &str| {
        stage.pages.take_all();
        stage.say(visit, word);
        let mut heard = news(&ear);
        heard.retain(|line| line.contains("tags"));
        let entered = stage.pages.take_all();
        let written = entered
            .iter()
            .any(|entry| matches!(entry, Entry::Tagged(..)));
        (heard, written)
    };
    assert_eq!(
        tags("get"),
        (vec!["0 has the tags one;Two".to_owned()], true)
    );
    assert_eq!(tags("get"), (vec![], false));
    assert_eq!(say(&mut stage, visit, "has", &ear), 1);
    let mut tags = |word: &str| {
        stage.say(visit, word);
        let mut heard = news(&ear);
        heard.retain(|line| line.contains("tags"));
        heard
    };
    assert_eq!(tags("lose"), ["0 has the tags one"]);
    assert_eq!(tags("lose"), [""; 0]);
}

#[test]
fn a_room_without_a_group_has_neither_members_nor_others() {
    let member = |is_negated| {
        asks(
            is_negated,
            Quality::Member {
                is_other: false,
                group: 0,
            },
        )
    };
    let stacks: [&[Setup]; 2] = [
        &[says("in"), member(false), whispers("in")],
        &[says("out"), member(true), whispers("out")],
    ];
    for (group, heard) in [(0, [0, 0]), (7, [0, 1]), (5, [1, 0])] {
        let settings = Settings {
            owner: owner(),
            group,
            ..Settings::default()
        };
        let mut stage = Stage::opened(settings, Vec::new(), &stacks);
        let ear = Ear::default();
        let mut somebody = arrival(2, 2, &ear);
        somebody.profile.groups = vec![5];
        stage.room.apply(Command::Enter(Box::new(somebody)));
        let visit = VisitId::new(2);
        let said = ["in", "out"].map(|word| say(&mut stage, visit, word, &ear));
        assert_eq!(said, heard, "group {group}");
    }
}

/// An effect that people are given by a box, how much it matters, and whether it leaves alone what they put on themselves.
fn dresses(effect_id: u16, priority: u8, spares_own: bool) -> Setup {
    effect(Deed::Style(Box::new(Style::Effect(Costume {
        effect: Some(effect_id),
        priority,
        spares_own,
        users: UserSource::Trigger,
    }))))
}

fn worn(stage: &mut Stage, visit: VisitId, word: &str, ear: &Ear) -> Vec<String> {
    ear.take();
    stage.say(visit, word);
    let mut heard = news(ear);
    heard.retain(|line| line.contains("wears"));
    heard
}

#[test]
fn what_matters_less_does_not_take_the_place_of_what_matters_more() {
    let (mut stage, visit, ear) = with(&[
        &[says("low"), dresses(5, 0, false)],
        &[says("high"), dresses(6, 2, false)],
        &[says("spare"), dresses(8, 2, true)],
    ]);
    assert_eq!(worn(&mut stage, visit, "low", &ear), ["0 wears 5"]);
    assert_eq!(worn(&mut stage, visit, "high", &ear), ["0 wears 6"]);
    assert_eq!(worn(&mut stage, visit, "low", &ear), [""; 0]);
    // What they put on themselves matters to no box but one that says so. Nobody may say all this in one breath.
    stage.ticks(10, &ear);
    stage.room.apply(Command::Order(visit, Order::Wear(9)));
    assert_eq!(worn(&mut stage, visit, "spare", &ear), [""; 0]);
    assert_eq!(worn(&mut stage, visit, "low", &ear), ["0 wears 5"]);
    assert_eq!(worn(&mut stage, visit, "spare", &ear), ["0 wears 8"]);
}

#[test]
fn what_a_box_has_a_bot_wear_does_not_become_its_own() {
    let stacks = [5, 0].map(|number| {
        let bots = Setup::Selector(Selector {
            narrows: false,
            inverts: false,
            seeks: Sought::Sorts(Sorts::of(BOTS)),
        });
        let dress = effect(Deed::Style(Box::new(Style::Effect(Costume {
            effect: Some(number),
            priority: 1,
            spares_own: false,
            users: UserSource::Selector,
        }))));
        [says(if number == 0 { "off" } else { "on" }), bots, dress]
    });
    let bare = standing(bot(50), at(3, 1));
    let mut glowing = standing(bot(51), at(3, 2));
    glowing.bot.effect = 8;
    let Stage { room, pages } = Stage::with(&[&stacks[0], &stacks[1]]);
    let room = room.with_bots(vec![bare, glowing]);
    let mut stage = Stage { room, pages };
    let (owner, ear) = stage.enter_owner();
    for (word, told) in [("on", [5, 5]), ("off", [0, 0])] {
        let told = [
            format!("0 wears {}", told[0]),
            format!("1 wears {}", told[1]),
        ];
        assert_eq!(worn(&mut stage, owner, word, &ear), told);
        stage.pages.take_all();
        let own = [50, 51].map(|bot| {
            let lesson = Command::Teach(owner, BotId::new(bot), Box::new(Lesson::Roam));
            stage.room.apply(lesson);
            let written = stage.pages.take();
            let [BotEntry::Changed(lodger)] = written.as_slice() else {
                panic!("something else was entered: {written:?}");
            };
            lodger.bot.effect
        });
        assert_eq!(own, [0, 8]);
    }
}

#[test]
fn what_is_done_with_a_chair_as_somebody_sits_on_it_is_written_down_last() {
    let sits = Setup::Trigger(Trigger::Acts(Action::Sit));
    let there = Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::FurniIn(Area::new([2, 1, 1, 1])),
    });
    let toggle = effect(Deed::Toggle {
        picks: Picks {
            source: FurniSource::Selector,
            ..Picks::default()
        },
        backwards: false,
    });
    let mut stage = Stage::around(Vec::new(), &[&[sits, there, toggle]]);
    let (owner, ear) = stage.enter_owner();
    settle(&mut stage.room, owner, FURNITURE);
    let mut chair = piece(LAMP, "default", 2, FURNITURE, 0.0).item;
    std::sync::Arc::make_mut(&mut chair.definition).allows_sitting = true;
    let place = Placement::Floor(FURNITURE, Direction::North);
    stage.pages.take_all();
    ear.take();
    stage
        .room
        .apply(Command::Place(owner, Box::new(chair), place));
    assert!(news(&ear).iter().any(|line| line.starts_with("1=1 ")));
    let entered = stage.pages.take_all().into_iter();
    let states = entered.filter_map(|entry| match entry {
        Entry::Placed(_, record) => Some(("placed", record.state)),
        Entry::Changed(record) => Some(("changed", record.state)),
        _ => None,
    });
    let states: Vec<_> = states.collect();
    assert_eq!(
        states,
        [("placed", "0".to_owned()), ("changed", "1".to_owned())]
    );
}

#[test]
fn an_effect_is_only_for_those_it_is_kept_for_and_a_rider_keeps_the_saddle() {
    let gear = Gear {
        reserved: [(5, 4)].into(),
        ..Gear::default()
    };
    let settings = Settings {
        owner: owner(),
        gear: std::sync::Arc::new(gear),
        ..Settings::default()
    };
    let stack: &[Setup] = &[says("go"), dresses(5, 2, false)];
    let mut stage = Stage::opened(settings, Vec::new(), &[stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, at(1, 1));
    assert_eq!(worn(&mut stage, visit, "go", &ear), [""; 0]);
    let higher = Ear::default();
    let mut newcomer = arrival(3, 3, &higher);
    newcomer.keys.rank = 4;
    stage.room.apply(Command::Enter(Box::new(newcomer)));
    let visit = VisitId::new(3);
    assert_eq!(worn(&mut stage, visit, "go", &higher), ["1 wears 5"]);

    let stack: &[Setup] = &[says("go"), dresses(5, 2, false)];
    let Stage { room, pages } = Stage::with(&[stack]);
    let room = room.with_pets(vec![Lodging {
        pet: horse(true, true),
        position: at(0, 0),
        height: 0.0,
        facing: Direction::East,
    }]);
    let mut stage = Stage { room, pages };
    let (visit, ear) = enter(&mut stage.room, 1);
    stage
        .room
        .apply(Command::Groom(visit, HORSE, Grooming::Ride));
    assert!(
        stage
            .ticks(1, &ear)
            .concat()
            .contains(&"1 wears 77".to_owned())
    );
    assert_eq!(worn(&mut stage, visit, "go", &ear), [""; 0]);
}
