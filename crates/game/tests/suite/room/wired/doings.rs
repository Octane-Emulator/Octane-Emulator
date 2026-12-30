//! Triggers that wait for what people do, or what is done with them, and what boxes tell people and have them do.

use octane_game::furniture::wired::{
    Action, Clicks, Deed, Dictation, Directive, GroupChange, Happening, Hearers, Holder, Keyword,
    Matching, Message, Mute, Selector, Setup, Sought, Trigger, UserSource,
};
use octane_game::{
    AlertLooks, Arrival, Away, ChatRules, Command, Direction, Entry, Gesture, Handling, IdleRules,
    ItemId, Order, Rights, Settings, VisitId, Voice, WiredCommand, WiredRules,
};
use octane_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, line, settle, tick};
use super::facts::{becomes, fact};
use super::{
    CARPET, FURNITURE, LAMP, Stage, calls, effect, news, owner, picked, piece, says, tells, toggles,
};

fn waits(happening: Happening) -> Setup {
    Setup::Trigger(Trigger::Happens(happening))
}

fn whispers(text: &str) -> Setup {
    effect(tells(text))
}

fn directs(directive: Directive) -> Setup {
    effect(Deed::Direct(Box::new(directive)))
}

/// What somebody reads that boxes have written.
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

/// Lets somebody else in, who stands next to the door then.
fn enter_another(stage: &mut Stage, first: VisitId) -> (VisitId, Ear) {
    settle(&mut stage.room, first, at(1, 1));
    enter(&mut stage.room, 3)
}

#[test]
fn falling_asleep_and_waking_up_set_boxes_off() {
    let (mut stage, visit, ear) = with(&[
        &[waits(Happening::DozesOff), whispers("sleeps")],
        &[waits(Happening::WakesUp), whispers("wakes")],
    ]);
    stage.room.apply(Command::Order(visit, Order::Sleep));
    // Reading that wakes them, which is what the other waits for.
    assert_eq!(
        news(&ear),
        [
            "0 sleeps",
            "0 wakes",
            "10=1 11=1",
            "0 whispers sleeps",
            "20=1 21=1",
            "0 whispers wakes"
        ]
    );
    stage.say(visit, "hello");
    assert_eq!(news(&ear), ["0 says hello"], "they were awake already");
}

#[test]
fn whoever_does_nothing_for_long_enough_falls_asleep_for_boxes_too() {
    let settings = Settings {
        owner: owner(),
        idling: Some(IdleRules {
            sleep_after: 2,
            leave_after: 100,
        }),
        ..Settings::default()
    };
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.1);
    let toggles = effect(super::toggle(&[LAMP]));
    let stacks: &[&[Setup]] = &[&[waits(Happening::DozesOff), toggles]];
    let mut stage = Stage::opened(settings, vec![lamp], stacks);
    let (_, ear) = enter(&mut stage.room, 2);
    let heard = stage.ticks(4, &ear);
    assert_eq!(heard[2], ["0 sleeps", "1=1 10=1 11=1"]);
    assert_eq!(heard[3], [""; 0], "they sleep on");
}

#[test]
fn walking_away_and_talking_wake_somebody() {
    let toggles = || effect(super::toggle(&[LAMP]));
    let (mut stage, visit, ear) = with(&[&[waits(Happening::WakesUp), toggles()]]);
    let wakes_by = |stage: &mut Stage, command| {
        stage.room.apply(Command::Order(visit, Order::Sleep));
        ear.take();
        stage.room.apply(command);
        let heard = news(&ear);
        tick(&mut stage.room);
        ear.take();
        heard.iter().any(|line| line.contains("10="))
    };
    assert!(wakes_by(&mut stage, Command::Walk(visit, at(1, 1))));
    let said = Command::Say(visit, Box::new(line(Voice::Talk, "a")));
    assert!(wakes_by(&mut stage, said));
    assert!(wakes_by(&mut stage, Command::PutAway(visit)));
    assert!(wakes_by(
        &mut stage,
        Command::Gesture(visit, Gesture::Dance(1))
    ));
    assert!(!wakes_by(&mut stage, Command::Look(visit, at(3, 1))));
}

#[test]
fn being_kept_quiet_or_seated_does_not_wake_anybody() {
    let hush = directs(Directive::Mute(Mute {
        message: "hush".to_owned(),
        ..Mute::default()
    }));
    let (mut stage, visit, ear) = with(&[
        &[waits(Happening::DozesOff), hush],
        &[waits(Happening::WakesUp), whispers("wakes")],
    ]);
    stage.room.apply(Command::Order(visit, Order::Sleep));
    assert_eq!(whispered(&ear), ["0 whispers hush"]);
}

#[test]
fn a_dance_begins_once_and_ends_once() {
    let (mut stage, visit, ear) = with(&[
        &[waits(Happening::BeginsDancing), whispers("begins")],
        &[waits(Happening::StopsDancing), whispers("ends")],
    ]);
    let mut heard = |command| {
        stage.room.apply(command);
        whispered(&ear)
    };
    let dance = |dance| Command::Gesture(visit, Gesture::Dance(dance));
    assert_eq!(heard(dance(1)), ["0 whispers begins"]);
    assert_eq!(heard(dance(1)), [""; 0]);
    assert_eq!(heard(Command::Order(visit, Order::Dance(1))), [""; 0]);
    assert_eq!(heard(dance(0)), ["0 whispers ends"]);
    assert_eq!(heard(dance(0)), [""; 0]);
    // A command that has them dance does so unnoticed.
    let order = |order| Command::Order(visit, order);
    assert_eq!(heard(order(Order::Dance(2))), [""; 0]);
    assert_eq!(heard(order(Order::Dance(0))), [""; 0]);
    assert_eq!(heard(dance(2)), ["0 whispers begins"]);
    assert_eq!(heard(order(Order::Sit)), ["0 whispers ends"]);
    assert_eq!(heard(order(Order::Stand)), [""; 0]);
    assert_eq!(heard(dance(1)), ["0 whispers begins"]);
    assert_eq!(
        heard(Command::Gesture(visit, Gesture::Act(1))),
        ["0 whispers ends"]
    );
    assert_eq!(heard(dance(1)), ["0 whispers begins"]);
    assert_eq!(heard(order(Order::Sleep)), ["0 whispers ends"]);
}

#[test]
fn a_chair_ends_a_dance_and_only_then_are_they_seated() {
    let mut chair = piece(LAMP, "default", 1, FURNITURE, 0.0);
    std::sync::Arc::make_mut(&mut chair.item.definition).allows_sitting = true;
    let mut stage = Stage::around(
        vec![chair],
        &[
            &[Setup::Trigger(Trigger::Acts(Action::Sit)), whispers("sits")],
            &[waits(Happening::StopsDancing), whispers("ends")],
        ],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.room.apply(Command::Gesture(visit, Gesture::Dance(1)));
    settle(&mut stage.room, visit, FURNITURE);
    assert_eq!(whispered(&ear), ["0 whispers ends", "0 whispers sits"]);
}

#[test]
fn whoever_a_box_wakes_as_they_fall_asleep_is_seen_awake() {
    let (mut stage, visit, ear) = with(&[&[waits(Happening::StopsDancing), whispers("ends")]]);
    stage.room.apply(Command::Gesture(visit, Gesture::Dance(1)));
    ear.take();
    stage.room.apply(Command::Order(visit, Order::Sleep));
    // Reading that has woken them.
    let told = [
        "0 dances 0",
        "0 wakes",
        "10=1 11=1",
        "0 whispers ends",
        "0 wakes",
    ];
    assert_eq!(news(&ear), told);
}

#[test]
fn whoever_a_box_moves_off_a_chair_that_ends_their_dance_is_seen_there_last() {
    let mut chair = piece(LAMP, "default", 1, FURNITURE, 0.0);
    std::sync::Arc::make_mut(&mut chair.item.definition).allows_sitting = true;
    let goes = becomes(fact(Holder::User, "@position"), 0x0102);
    let stacks: &[&[Setup]] = &[&[waits(Happening::StopsDancing), goes]];
    let mut stage = Stage::around(vec![chair], stacks);
    let (owner, ear) = stage.enter_owner();
    settle(&mut stage.room, owner, at(1, 0));
    stage.room.apply(Command::Gesture(owner, Gesture::Dance(1)));
    ear.take();
    let under = Command::Move(owner, ItemId::new(LAMP), at(1, 0), Direction::East);
    stage.room.apply(under);
    let told = ear.take();
    let last = told.iter().rfind(|line| line.starts_with("0 "));
    assert_eq!(
        last.map(String::as_str),
        Some("0 rides to 1,2 at 0.0 in 500"),
        "{told:?}"
    );
    assert!(told.iter().any(|line| line.contains("/sit")), "{told:?}");
}

#[test]
fn whoever_gets_something_as_they_wake_up_to_put_something_away_is_seen_with_it() {
    let gets = becomes(fact(Holder::User, "@handitem_id"), 5);
    let (mut stage, visit, ear) = with(&[&[waits(Happening::WakesUp), gets]]);
    stage.room.apply(Command::Order(visit, Order::Hold(7)));
    stage.room.apply(Command::Order(visit, Order::Sleep));
    ear.take();
    stage.room.apply(Command::PutAway(visit));
    let told = ["0 wakes", "0 holds 5", "10=1 11=1", "0 holds 5"];
    assert_eq!(news(&ear), told);
    stage.room.apply(Command::PutAway(visit));
    assert_eq!(news(&ear), ["0 holds 0"], "they were awake");
}

#[test]
fn whoever_goes_away_twice_is_back() {
    let (mut stage, visit, ear) = with(&[&[waits(Happening::DozesOff), toggles(&[LAMP])]]);
    let away = || {
        let (gone, back) = ("gone".to_owned(), "back".to_owned());
        Command::Order(visit, Order::GoAway(Box::new(Away { gone, back })))
    };
    stage.room.apply(away());
    assert_eq!(news(&ear), ["0 sleeps", "1=1 10=1 11=1", "0 whispers gone"]);
    stage.room.apply(away());
    assert_eq!(news(&ear), ["0 wakes", "0 whispers back"]);
}

#[test]
fn whatever_comes_to_somebodys_hand_sets_boxes_off() {
    let (mut stage, visit, ear) = with(&[
        &[waits(Happening::TakesItem(5)), whispers("five")],
        &[waits(Happening::TakesItem(0)), whispers("any")],
    ]);
    let (other, _) = enter_another(&mut stage, visit);
    let order = |visit, item| Command::Order(visit, Order::Hold(item));
    stage.room.apply(order(visit, 5));
    assert_eq!(whispered(&ear), [""; 0], "a command does so unnoticed");
    let mut heard = |item| {
        stage.room.apply(order(other, item));
        stage.room.apply(Command::HandTo(other, 2));
        for _ in 0..4 {
            tick(&mut stage.room);
        }
        whispered(&ear)
    };
    assert_eq!(heard(5), ["0 whispers five", "0 whispers any"]);
    assert_eq!(
        heard(5),
        ["0 whispers five", "0 whispers any"],
        "or once more"
    );
    assert_eq!(heard(6), ["0 whispers any"]);
    assert_eq!(heard(0), [""; 0], "nothing is nothing");
}

#[test]
fn whoever_is_given_something_by_somebody_gets_it_too() {
    let (mut stage, visit, ear) = with(&[&[waits(Happening::TakesItem(5)), whispers("%user%")]]);
    let (_other, theirs) = enter_another(&mut stage, visit);
    stage.room.apply(Command::Order(visit, Order::Hold(5)));
    ear.take();
    theirs.take();
    stage.room.apply(Command::HandTo(visit, 3));
    for _ in 0..4 {
        tick(&mut stage.room);
    }
    assert_eq!(whispered(&theirs), ["1 whispers user 3"]);
    assert_eq!(whispered(&ear), [""; 0]);
}

#[test]
fn a_dice_sets_boxes_off_once_it_rests() {
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.1);
    let dice = piece(CARPET, "dice", 1, at(1, 0), 0.0);
    let wheel = piece(3, "colorwheel", 1, at(1, 2), 0.0);
    let toggles = effect(super::toggle(&[LAMP]));
    // It has one side only.
    let waits = |number| waits(Happening::DiceRests(number));
    let mut stage = Stage::around(
        vec![lamp, dice, wheel],
        &[
            &[waits(1), toggles, whispers("nobody")],
            &[waits(2), whispers("two")],
        ],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    let roll = Command::Handle(visit, ItemId::new(3), Handling::Roll);
    stage.room.apply(roll);
    let heard: Vec<String> = stage.ticks(6, &ear).concat();
    assert!(
        !heard.iter().any(|line| line.contains("10=")),
        "a wheel is no dice: {heard:?}"
    );
    let roll = Command::Handle(visit, ItemId::new(CARPET), Handling::Roll);
    stage.room.apply(roll);
    let heard: Vec<String> = stage.ticks(6, &ear).concat();
    // It is not said who has rolled it, so there is nobody to tell.
    assert!(heard.contains(&"1=1 10=1 11=1".to_owned()), "{heard:?}");
    assert!(
        !heard.iter().any(|line| line.contains("whispers")),
        "{heard:?}"
    );
}

#[test]
fn a_key_sets_boxes_off_that_wait_for_it_or_for_any() {
    let (mut stage, visit, ear) = with(&[
        &[waits(Happening::PressesKey(65)), whispers("a")],
        &[waits(Happening::PressesKey(0)), whispers("any")],
    ]);
    let mut heard = |key| {
        stage.room.apply(WiredCommand::PressKey(visit, key).into());
        whispered(&ear)
    };
    assert_eq!(heard(65), ["0 whispers a", "0 whispers any"]);
    assert_eq!(heard(-3), ["0 whispers any"]);
}

#[test]
fn a_room_begins_once_and_before_anybody_is_in() {
    let toggles = effect(super::toggle(&[LAMP]));
    let mut stage = Stage::with(&[&[waits(Happening::RoomOpens), whispers("hello"), toggles]]);
    let ear = Ear::default();
    let comes = |user| Command::Enter(Box::new(arrival(user, u64::try_from(user).unwrap(), &ear)));
    stage.room.apply(comes(2));
    let heard = ear.take();
    assert!(
        !heard
            .iter()
            .any(|line| line.contains("hello") || line.contains("10="))
    );
    let changed = stage.pages.take_all();
    assert!(
        matches!(&changed[..], [Entry::Changed(record)] if record.state == "1"),
        "{changed:?}"
    );
    stage.room.apply(comes(3));
    tick(&mut stage.room);
    assert!(stage.pages.take_all().is_empty(), "once is enough");
}

fn own_name(is_hidden: bool, by_owner: bool) -> Setup {
    waits(Happening::SaysOwnName(Keyword {
        key: "whatever".to_owned(),
        matching: Matching::Whole,
        by_owner,
        is_hidden,
    }))
}

#[test]
fn somebody_who_says_their_name_sets_boxes_off() {
    let (mut stage, visit, ear) = with(&[&[own_name(false, false), whispers("$(trigger_text)?")]]);
    stage.say(visit, "I am USER 2!");
    let told = [
        "10=1 11=1",
        "0 whispers I am USER 2!?",
        "0 says I am USER 2!",
    ];
    assert_eq!(news(&ear), told);
    stage.say(visit, "user 3");
    assert_eq!(news(&ear), ["0 says user 3"], "that is somebody else");
    let whisper = line(Voice::Whisper(2), "user 2");
    stage.room.apply(Command::Say(visit, Box::new(whisper)));
    assert_eq!(
        whispered(&ear),
        ["0 whispers user 2"],
        "and it is whispered"
    );
}

#[test]
fn a_name_can_be_kept_to_oneself_and_be_the_owners_only() {
    let (mut stage, visit, ear) = with(&[&[own_name(true, false)], &[own_name(false, true)]]);
    let (_other, theirs) = enter_another(&mut stage, visit);
    ear.take();
    stage.say(visit, "user 2");
    // It needs no effect for that.
    assert_eq!(news(&ear), ["10=1", "0 whispers user 2"]);
    assert_eq!(news(&theirs), ["10=1"]);
}

#[test]
fn a_line_is_one_thing_whichever_way_boxes_wait_for_it() {
    let (mut stage, visit, ear) = with(&[
        &[own_name(false, false), whispers("name")],
        &[says("hello"), whispers("word")],
    ]);
    stage.say(visit, "hello, user 2 here");
    // What waits for a word has its turn first.
    let told = [
        "20=1 21=1",
        "0 whispers word",
        "10=1 11=1",
        "0 whispers name",
        "0 says hello, user 2 here",
    ];
    assert_eq!(news(&ear), told);
}

#[test]
fn of_a_whisper_boxes_know_only_that_there_was_one() {
    let any = |is_hidden| {
        Setup::Trigger(Trigger::Says(Keyword {
            matching: Matching::Anything,
            is_hidden,
            ..Keyword::default()
        }))
    };
    let quotes = whispers("[$(trigger_text)]");
    let (mut stage, visit, ear) = with(&[&[any(false), quotes], &[says("secret"), whispers("no")]]);
    let (_other, theirs) = enter_another(&mut stage, visit);
    ear.take();
    let whisper = || Command::Say(visit, Box::new(line(Voice::Whisper(3), "secret")));
    stage.room.apply(whisper());
    assert_eq!(whispered(&ear), ["0 whispers []", "0 whispers secret"]);
    assert_eq!(whispered(&theirs), ["0 whispers secret"]);

    let (mut stage, visit, ear) = with(&[&[any(true)]]);
    let (_other, theirs) = enter_another(&mut stage, visit);
    ear.take();
    stage.room.apply(Command::Say(
        visit,
        Box::new(line(Voice::Whisper(3), "secret")),
    ));
    assert_eq!(whispered(&ear), ["0 whispers secret"]);
    assert_eq!(whispered(&theirs), [""; 0], "it goes to nobody else");
}

#[test]
fn a_click_tile_is_told_apart_from_other_furniture() {
    let tile = piece(CARPET, "room_invisible_click_tile", 1, at(1, 0), 0.0);
    let lamp = piece(LAMP, "default", 3, FURNITURE, 0.1);
    let tiles = |items: &[i32]| waits(Happening::ClicksTile(picked(items)));
    let furniture = Setup::Trigger(Trigger::Clicks(picked(&[CARPET])));
    let mut stage = Stage::around(
        vec![tile, lamp],
        &[
            &[tiles(&[CARPET, LAMP]), whispers("tile")],
            &[furniture, whispers("furniture")],
        ],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.room.apply(Command::Click(visit, ItemId::new(CARPET)));
    assert_eq!(whispered(&ear), ["0 whispers furniture", "0 whispers tile"]);
    stage.room.apply(Command::Click(visit, ItemId::new(LAMP)));
    assert_eq!(whispered(&ear), [""; 0]);
}

#[test]
fn a_tile_that_is_gone_is_not_waited_for_any_more() {
    let mut setup = waits(Happening::ClicksTile(picked(&[CARPET, LAMP])));
    assert!(setup.mentions(ItemId::new(CARPET)));
    setup.forget(ItemId::new(CARPET));
    assert_eq!(setup, waits(Happening::ClicksTile(picked(&[LAMP]))));
}

#[test]
fn a_group_somebody_comes_into_sets_boxes_off_wherever_they_are() {
    let waits = |has_left, group| waits(Happening::ChangesGroup(GroupChange { has_left, group }));
    let settings = Settings {
        owner: owner(),
        group: 7,
        ..Settings::default()
    };
    let stacks: &[&[Setup]] = &[
        &[waits(false, None), whispers("in ours")],
        &[waits(true, None), whispers("out of ours")],
        &[waits(false, Some(9)), whispers("in nine")],
    ];
    let mut stage = Stage::opened(settings, Vec::new(), stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    let mut heard = |group, has_left| {
        let change = WiredCommand::ChangeGroup(visit, group, has_left);
        stage.room.apply(change.into());
        whispered(&ear)
    };
    assert_eq!(heard(7, false), ["0 whispers in ours"]);
    assert_eq!(heard(7, true), ["0 whispers out of ours"]);
    assert_eq!(heard(9, false), ["0 whispers in nine"]);
    assert_eq!(heard(9, true), [""; 0]);
    assert_eq!(heard(0, false), [""; 0]);
}

fn message(text: &str, to_everybody: bool) -> Message {
    Message {
        text: text.to_owned(),
        to_everybody,
        ..Message::default()
    }
}

#[test]
fn an_alert_opens_a_window() {
    let one = directs(Directive::Alert(message(
        "%username% of %online%, %roomsloaded%",
        false,
    )));
    let all = directs(Directive::Alert(message(
        "%username% $(trigger_text)",
        true,
    )));
    let none = directs(Directive::Alert(message("", true)));
    let (mut stage, visit, ear) = with(&[
        &[says("one"), one],
        &[says("all"), all],
        &[says("none"), none],
    ]);
    let (other, theirs) = enter_another(&mut stage, visit);
    ear.take();
    stage.say(other, "one");
    // It does not wait for the boxes to light up.
    let told = ["told user 3 of 7, 3", "10=1 11=1", "1 says one"];
    assert_eq!(news(&theirs), told);
    assert_eq!(news(&ear), ["10=1 11=1", "1 says one"]);
    stage.say(other, "all");
    assert_eq!(news(&ear), ["told user 3 all", "20=1 21=1", "1 says all"]);
    stage.say(other, "none");
    assert_eq!(
        news(&ear),
        ["30=1 31=1", "1 says none"],
        "nothing to read opens none"
    );
}

#[test]
fn an_alert_can_look_as_it_did_in_the_past() {
    let rules = WiredRules {
        alerts: AlertLooks::Old,
        ..WiredRules::default()
    };
    let alert = directs(Directive::Alert(message("hello", false)));
    let mut stage = Stage::by(rules, Vec::new(), &[&[says("a"), alert]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "a");
    assert_eq!(
        news(&ear),
        ["told as of old hello", "10=1 11=1", "0 says a"]
    );
}

#[test]
fn whoever_a_box_has_say_something_says_it_to_those_who_would_hear_them() {
    let own = directs(Directive::Utter(message("I am %user%", false)));
    let all = directs(Directive::Utter(message(":sit I am %user%", true)));
    let hears = says("I am");
    let (mut stage, visit, ear) = with(&[
        &[says("own"), own],
        &[says("all"), all],
        &[hears, whispers("heard")],
    ]);
    let (_other, theirs) = enter_another(&mut stage, visit);
    ear.take();
    stage.say(visit, "own");
    assert_eq!(
        news(&ear),
        ["0 says I am user 2", "10=1 11=1", "0 says own"]
    );
    assert_eq!(news(&theirs), ["10=1 11=1", "0 says own"]);
    stage.say(visit, "all");
    // It is no command, whatever it looks like, and no box hears it.
    let told = ["0 says :sit I am user 2", "20=1 21=1", "0 says all"];
    assert_eq!(news(&theirs), told);
    assert_eq!(news(&ear), told);
}

#[test]
fn whoever_may_not_talk_is_not_made_to() {
    let all = directs(Directive::Utter(message("hello", true)));
    let mut stage = Stage::with(&[&[says("all"), all]]);
    let mut talks = |visit: VisitId, ear: &Ear, commands: Vec<Command<Ear>>| {
        for command in commands {
            stage.room.apply(command);
        }
        ear.take();
        stage.say(visit, "all");
        let mut told = news(ear);
        told.retain(|line| !line.contains('='));
        // The last is what they say themselves, which the hotel has let them.
        told.pop();
        told
    };
    let enters = |user, change: fn(&mut Arrival<Ear>)| {
        let ear = Ear::default();
        let mut comes = arrival(user, u64::try_from(user).unwrap(), &ear);
        change(&mut comes);
        let visit = comes.visit;
        (visit, ear, Command::Enter(Box::new(comes)))
    };
    let (guest, ear, comes) = enters(2, |_| {});
    assert_eq!(talks(guest, &ear, vec![comes]), ["0 says hello"]);
    let here = Command::Mute(guest, i64::MAX);
    let told = [format!("hushed for {}", i32::MAX)];
    assert_eq!(talks(guest, &ear, vec![here]), told);
    // Of that the hotel has told them.
    let everywhere = Command::Silence(guest, i64::MAX);
    assert_eq!(talks(guest, &ear, vec![everywhere]), [""; 0]);
    let let_off = vec![Command::Silence(guest, 0), Command::Mute(guest, 0)];
    assert_eq!(talks(guest, &ear, let_off), ["0 says hello"]);
    assert_eq!(talks(guest, &ear, vec![Command::Hush(true)]), [""; 0]);

    // Neither holds for those who decide something there or are always heard, but what holds everywhere does.
    let decides: fn(&mut Arrival<Ear>) = |comes| comes.rights = Rights::Given;
    let is_heard: fn(&mut Arrival<Ear>) = |comes| comes.presence.is_always_heard = true;
    for (user, unit, change) in [(3, 1, decides), (4, 2, is_heard)] {
        let (visit, ear, comes) = enters(user, change);
        let muted = Command::Mute(visit, i64::MAX);
        let told = talks(visit, &ear, vec![comes, muted]);
        assert_eq!(told, [format!("{unit} says hello")]);
        let everywhere = Command::Silence(visit, i64::MAX);
        assert_eq!(talks(visit, &ear, vec![everywhere]), [""; 0]);
    }
}

#[test]
fn whoever_comes_in_muted_everywhere_is_not_made_to_talk_either() {
    let all = directs(Directive::Utter(message("hello", true)));
    let mut stage = Stage::with(&[&[says("all"), all]]);
    let ear = Ear::default();
    let mut comes = arrival(2, 2, &ear);
    comes.silenced_until = i64::MAX;
    stage.room.apply(Command::Enter(Box::new(comes)));
    ear.take();
    stage.say(VisitId::new(2), "all");
    assert_eq!(news(&ear), ["10=1 11=1", "0 says all"]);
}

#[test]
fn what_the_room_does_not_want_to_hear_is_not_in_what_a_box_has_somebody_say() {
    let all = directs(Directive::Utter(message("darn it", true)));
    let settings = Settings {
        owner: owner(),
        chat: ChatRules {
            banned_words: vec!["darn".to_owned()],
            ..ChatRules::default()
        },
        ..Settings::default()
    };
    let mut stage = Stage::opened(settings, Vec::new(), &[&[says("all"), all]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "all");
    assert_eq!(news(&ear)[0], "0 says bobba it");
}

/// What somebody was kept from, and by whom.
fn muted(stage: &Stage) -> Vec<(VisitId, i64)> {
    let entered = stage.pages.take_all().into_iter();
    let muted = entered.filter_map(|entry| match entry {
        Entry::Muted(visit, until) => Some((visit, until)),
        _ => None,
    });
    muted.collect()
}

#[test]
fn a_box_keeps_people_quiet_who_decide_nothing_there() {
    let hush = |minutes, text: &str| {
        directs(Directive::Mute(Mute {
            minutes,
            message: text.to_owned(),
            users: UserSource::Trigger,
        }))
    };
    let (mut stage, visit, ear) = with(&[
        &[says("quiet"), hush(5, "hush, %user% :)")],
        &[says("short"), hush(1, "shorter")],
        &[says("long"), hush(6, "")],
    ]);
    stage.say(visit, "quiet");
    let told = [
        "hushed for 300",
        "0 whispers hush, user 2 :)",
        "10=1 11=1",
        "0 says quiet",
    ];
    assert_eq!(news(&ear), told);
    let was = muted(&stage);
    assert!(matches!(was[..], [(who, _)] if who == visit), "{was:?}");
    // Whoever may say nothing for longer is told nothing of a shorter time.
    stage.say(visit, "short");
    assert_eq!(news(&ear), ["20=1 21=1", "0 says short"]);
    assert_eq!(muted(&stage), []);
    stage.say(visit, "long");
    assert_eq!(news(&ear), ["hushed for 360", "30=1 31=1", "0 says long"]);
    assert_eq!(muted(&stage)[0].1, was[0].1 + 60);
}

#[test]
fn those_who_decide_something_or_cannot_be_kept_quiet_are_not() {
    let hush = directs(Directive::Mute(Mute::default()));
    let mut stage = Stage::with(&[&[says("quiet"), hush]]);
    let ear = Ear::default();
    for (user, change) in [(2, 0), (3, 1), (4, 2)] {
        let mut comes = arrival(user, u64::try_from(user).unwrap(), &ear);
        match change {
            0 => comes.rights = Rights::Given,
            1 => comes.wired.is_unkickable = true,
            _ => comes.presence.is_always_heard = true,
        }
        stage.room.apply(Command::Enter(Box::new(comes)));
        stage.say(VisitId::new(u64::try_from(user).unwrap()), "quiet");
    }
    assert_eq!(muted(&stage), []);
}

#[test]
fn a_command_is_for_the_hotel_to_carry_out() {
    let order = |line: &str, author| {
        directs(Directive::Command(Dictation {
            line: line.to_owned(),
            users: UserSource::Trigger,
            author,
        }))
    };
    let (mut stage, visit, _ear) = with(&[
        &[says("theirs"), order(":sit", 9)],
        &[says("old"), order("sit", 0)],
        &[says("none"), order("", 9)],
    ]);
    let mut entered = |word| {
        stage.say(visit, word);
        stage.pages.take_all()
    };
    let commanded = |by, line: &str| Entry::Commanded {
        who: vec![visit],
        by,
        line: line.to_owned(),
    };
    assert_eq!(entered("theirs"), [commanded(9, ":sit")]);
    // One of old goes by whoever has the box.
    assert_eq!(entered("old"), [commanded(1, "sit")]);
    assert_eq!(entered("none"), []);
}

#[test]
fn clients_are_told_what_becomes_of_clicks() {
    let clicks = directs(Directive::Clicks(Clicks::of(2, 1, UserSource::Trigger)));
    let (mut stage, visit, ear) = with(&[&[says("through"), clicks]]);
    stage.say(visit, "through");
    let told = [
        "clicks on people: 2, on furniture: 1",
        "10=1 11=1",
        "0 says through",
    ];
    assert_eq!(news(&ear), told);
}

/// A box that has whoever a selector finds hear what is said.
fn heard_by(colour: i32) -> Setup {
    directs(Directive::Audience(Hearers {
        users: UserSource::Selector,
        colour,
    }))
}

/// One that finds whoever goes by a name.
fn finds(name: &str) -> Setup {
    Setup::Selector(Selector {
        narrows: false,
        inverts: false,
        seeks: Sought::Named(name.to_owned()),
    })
}

#[test]
fn a_line_can_be_for_some_only() {
    let mut stage = Stage::with(&[&[says("psst"), finds("user 3"), heard_by(4)]]);
    let (first, own) = enter(&mut stage.room, 2);
    settle(&mut stage.room, first, at(1, 0));
    let (second, meant) = enter(&mut stage.room, 3);
    settle(&mut stage.room, second, at(1, 1));
    let (_, other) = enter(&mut stage.room, 4);
    own.take();
    meant.take();
    stage.say(first, "psst");
    let last = |ear: &Ear| news(ear).last().cloned().unwrap_or_default();
    assert_eq!(last(&own), "0 says psst");
    assert_eq!(last(&meant), "0 says psst");
    assert_eq!(last(&other), "10=1 11=1 12=1");
    stage.say(first, "hello");
    assert_eq!(
        last(&other),
        "0 says hello",
        "the next line is for all again"
    );
}

#[test]
fn a_line_that_is_kept_can_be_whispered_to_some() {
    let key = Setup::Trigger(Trigger::Says(Keyword {
        key: "psst".to_owned(),
        is_hidden: true,
        ..Keyword::default()
    }));
    let mut stage = Stage::with(&[&[key, finds("user 3"), heard_by(0)]]);
    let (first, own) = enter(&mut stage.room, 2);
    settle(&mut stage.room, first, at(1, 0));
    let (second, meant) = enter(&mut stage.room, 3);
    settle(&mut stage.room, second, at(1, 1));
    let (_, other) = enter(&mut stage.room, 4);
    own.take();
    meant.take();
    stage.say(first, "psst");
    assert_eq!(whispered(&own), ["0 whispers psst"]);
    assert_eq!(whispered(&meant), ["0 whispers psst"]);
    assert_eq!(whispered(&other), [""; 0]);
}

#[test]
fn who_hears_a_line_is_only_said_by_the_stack_it_has_set_off() {
    // The second stack is called by the first, and was not set off by the line itself.
    let mut stage = Stage::with(&[
        &[says("psst"), calls(&[20], false)],
        &[says("other"), finds("nobody"), heard_by(1)],
    ]);
    let (first, _own) = enter(&mut stage.room, 2);
    settle(&mut stage.room, first, at(1, 0));
    let (_, other) = enter(&mut stage.room, 3);
    stage.say(first, "psst");
    assert_eq!(news(&other).last().map(String::as_str), Some("0 says psst"));
    stage.say(first, "other");
    assert!(!news(&other).contains(&"0 says other".to_owned()));
}

#[test]
fn an_alert_waits_for_what_changes_a_variable_in_its_stack() {
    let alert = directs(Directive::Alert(message("done", false)));
    let toggles = effect(super::toggle(&[LAMP]));
    let (mut stage, visit, ear) = with(&[&[says("a"), alert, toggles]]);
    stage.say(visit, "a");
    // Both go off either way, and the box that lies higher lights up first.
    let told = ["told done", "1=1 10=1 12=1 11=1", "0 says a"];
    assert_eq!(news(&ear), told);
}
