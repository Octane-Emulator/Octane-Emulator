//! Windows that wired opens for people, and what comes of what they do in them.

use std::sync::Arc;

use polaris_game::furniture::FloorItem;
use polaris_game::furniture::window::{
    Body, Choice, Dialog, Keyboard, Order, Question, Window, WindowKind,
};
use polaris_game::furniture::wired::{
    Answers, Deed, Happening, Picks, Quantifier, Setup, Trigger, UserSource, WindowCheck,
    WindowDeed,
};
use polaris_game::furniture::wired::{Check, Condition, FurniSource};
use polaris_game::{
    Command, Entry, Item, ItemId, Placement, Rights, Sway, VisitId, WiredCommand, WiredPass,
};
use polaris_game::{Direction, Position};
use polaris_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter};
use super::{CARPET, LAMP, Stage, effect, news, picked, piece, toggles};

/// The furniture with windows: two dialogs of a group, one of none, a keyboard and a question.
const SURE: i32 = 101;
const NOTE: i32 = 102;
const ALONE: i32 = 103;
const KEYS: i32 = 104;
const QUIZ: i32 = 105;

fn dialog(kind: WindowKind, group: &str, title: &str) -> Window {
    Window {
        group: group.to_owned(),
        title: title.to_owned(),
        body: Body::Dialog(Dialog {
            kind,
            text: "Well?".to_owned(),
            first: "Yes".to_owned(),
            second: (kind == WindowKind::Confirmation).then(|| "No".to_owned()),
        }),
    }
}

fn plain(title: &str, body: Body) -> Window {
    Window {
        group: String::new(),
        title: title.to_owned(),
        body,
    }
}

fn quiz(name: &str) -> Body {
    let option = |id: &str| Choice {
        id: id.to_owned(),
        text: "?".to_owned(),
    };
    Body::Question(Question {
        name: name.to_owned(),
        options: vec![option("left"), option("")],
    })
}

fn with_window(id: i32, position: Position, window: Window) -> FloorItem {
    let kind = match window.kind() {
        WindowKind::Notification => "wf_ui_notification",
        WindowKind::Warning => "wf_ui_warning",
        WindowKind::Confirmation => "wf_ui_confirmation",
        WindowKind::Keyboard => "wf_ui_keyboard",
        WindowKind::Question => "wf_ui_cutscene_options",
    };
    let mut item = piece(id, kind, 1, position, 0.0);
    item.item.window = Some(Arc::new(window));
    item
}

fn floor() -> Vec<FloorItem> {
    let keys = Keyboard {
        keys: vec![65, 13],
        ..Keyboard::default()
    };
    vec![
        piece(LAMP, "default", 3, at(2, 1), 0.0),
        piece(CARPET, "default", 1, at(1, 2), 0.0),
        with_window(
            SURE,
            at(1, 0),
            dialog(WindowKind::Confirmation, "one", "Sure"),
        ),
        with_window(
            NOTE,
            at(2, 0),
            dialog(WindowKind::Notification, "one", "Note"),
        ),
        with_window(
            ALONE,
            at(3, 0),
            dialog(WindowKind::Notification, "", "Alone"),
        ),
        with_window(KEYS, at(3, 1), plain("Keys", Body::Keyboard(keys))),
        with_window(QUIZ, at(2, 2), plain("Quiz", quiz("quiz"))),
    ]
}

fn clicks(id: i32) -> Setup {
    Setup::Trigger(Trigger::Clicks(picked(&[id])))
}

fn click(stage: &mut Stage, visit: VisitId, id: i32) {
    stage.room.apply(Command::Click(visit, ItemId::new(id)));
}

fn windows(opens: bool, ids: &[i32], reaches_group: bool) -> Setup {
    effect(Deed::Window(WindowDeed {
        opens,
        picks: picked(ids),
        users: UserSource::Trigger,
        reaches_group,
    }))
}

fn waits(ids: &[i32], inputs: &[&str]) -> Setup {
    Setup::Trigger(Trigger::Happens(Happening::AnswersWindow(Answers {
        picks: picked(ids),
        inputs: inputs.iter().map(|input| (*input).to_owned()).collect(),
    })))
}

fn ends(ids: &[i32]) -> Setup {
    Setup::Trigger(Trigger::Happens(Happening::EndsWindow(picked(ids))))
}

/// What somebody hears but for boxes that light up.
fn told(ear: &Ear) -> Vec<String> {
    let mut heard = news(ear);
    for line in &mut heard {
        if line.contains('=') {
            let states = line.split(' ').filter(|state| state.starts_with("1="));
            *line = states.collect();
        }
    }
    heard.retain(|line| !line.is_empty());
    heard
}

fn answer(stage: &mut Stage, visit: VisitId, id: i32, name: &str) {
    let answers =
        WiredCommand::AnswerWindow(visit, ItemId::new(id), 7, name.to_owned(), "v".to_owned());
    stage.room.apply(answers.into());
}

fn shut(stage: &mut Stage, visit: VisitId, id: i32) {
    let shuts = WiredCommand::ShutWindow(visit, ItemId::new(id));
    stage.room.apply(shuts.into());
}

const NOTHING: [&str; 0] = [];

#[test]
fn there_is_one_window_of_a_group_at_a_time() {
    let mut stage = Stage::around(
        floor(),
        &[
            &[clicks(CARPET), windows(true, &[SURE, NOTE, ALONE], false)],
            &[clicks(LAMP), windows(true, &[NOTE, ALONE], true)],
        ],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    ear.take();
    click(&mut stage, visit, CARPET);
    let opened = [
        "window 101 opens 2 'one' 'Sure'",
        "window 103 opens 0 '' 'Alone'",
    ];
    assert_eq!(told(&ear), opened, "the first of them, and what is in none");
    click(&mut stage, visit, CARPET);
    assert_eq!(told(&ear), NOTHING, "they are open");
    click(&mut stage, visit, LAMP);
    let replaced = [
        "window 101 shuts",
        "window 102 opens 0 'one' 'Note'",
        "window 103 shuts",
        "window 103 opens 0 '' 'Alone'",
    ];
    assert_eq!(told(&ear), replaced);
}

#[test]
fn wired_shuts_windows_without_triggers_hearing_of_it() {
    let mut stage = Stage::around(
        floor(),
        &[
            &[clicks(CARPET), windows(true, &[SURE, ALONE], false)],
            &[clicks(LAMP), windows(false, &[NOTE], false)],
            &[clicks(QUIZ), windows(false, &[NOTE], true)],
            &[ends(&[SURE, ALONE]), toggles(&[LAMP])],
        ],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    click(&mut stage, visit, CARPET);
    told(&ear);
    click(&mut stage, visit, LAMP);
    assert_eq!(told(&ear), NOTHING, "that one is not open");
    click(&mut stage, visit, QUIZ);
    assert_eq!(told(&ear), ["window 101 shuts"]);
    // Nor do they when the furniture goes.
    let (owner, _) = stage.enter_owner();
    told(&ear);
    stage.room.apply(Command::PickUp(owner, ItemId::new(ALONE)));
    let heard = told(&ear);
    assert!(heard.contains(&"window 103 shuts".to_owned()), "{heard:?}");
    assert!(!heard.concat().contains("1="), "{heard:?}");
}

#[test]
fn what_is_done_in_a_window_ends_it_and_sets_two_triggers_off() {
    let mut stage = Stage::around(
        floor(),
        &[
            &[clicks(CARPET), windows(true, &[SURE, ALONE, QUIZ], true)],
            &[waits(&[SURE], &["confirmation.primary"]), toggles(&[LAMP])],
            &[ends(&[SURE, QUIZ]), toggles(&[LAMP])],
        ],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    click(&mut stage, visit, CARPET);
    told(&ear);
    // A trigger waits for this, and their client for being told.
    answer(&mut stage, visit, SURE, "primary");
    let both = [
        "window 101: 7 primary 0 v",
        "window 101 shuts",
        "1=1",
        "1=2",
    ];
    assert_eq!(told(&ear), both);
    answer(&mut stage, visit, SURE, "primary");
    assert_eq!(told(&ear), ["window 101: 7 primary 1 v"], "it is over");
    answer(&mut stage, visit, QUIZ, "3");
    assert_eq!(told(&ear), ["window 105: 7 3 1 v"], "there are only two");
    answer(&mut stage, visit, QUIZ, "2");
    assert_eq!(told(&ear), ["window 105: 7 2 0 v", "1=0"]);
    shut(&mut stage, visit, ALONE);
    assert_eq!(told(&ear), NOTHING, "nobody waits for that");
    stage.ticks(2, &ear);

    click(&mut stage, visit, CARPET);
    told(&ear);
    shut(&mut stage, visit, QUIZ);
    assert_eq!(told(&ear), NOTHING, "a question is not just shut");
    shut(&mut stage, visit, SURE);
    assert_eq!(told(&ear), ["1=1"]);
}

#[test]
fn keys_are_never_answered_and_close_nothing() {
    let mut stage = Stage::around(
        floor(),
        &[
            &[clicks(CARPET), windows(true, &[KEYS], false)],
            &[waits(&[KEYS], &["keyboard.key_enter"]), toggles(&[LAMP])],
        ],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    answer(&mut stage, visit, KEYS, "key_enter");
    assert_eq!(told(&ear), NOTHING, "it is not open");
    click(&mut stage, visit, CARPET);
    told(&ear);
    answer(&mut stage, visit, KEYS, "key_enter");
    assert_eq!(told(&ear), ["1=1"]);
    // The letters that steer are none, and there are no others.
    answer(&mut stage, visit, KEYS, "key_a");
    answer(&mut stage, visit, KEYS, "key_b");
    assert_eq!(told(&ear), NOTHING);
    answer(&mut stage, visit, KEYS, "key_enter");
    assert_eq!(told(&ear), ["1=2"]);
}

#[test]
fn only_so_much_is_answered_in_a_second() {
    let stack = [clicks(CARPET), windows(true, &[SURE], false)];
    let mut stage = Stage::around(floor(), &[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    click(&mut stage, visit, CARPET);
    told(&ear);
    for _ in 0..30 {
        answer(&mut stage, visit, ALONE, "primary");
    }
    assert_eq!(told(&ear).len(), 20);
    // What ends one is none of that.
    answer(&mut stage, visit, SURE, "close");
    assert_eq!(told(&ear), ["window 101: 7 close 0 v"]);
    stage.ticks(2, &ear);
    answer(&mut stage, visit, ALONE, "primary");
    assert_eq!(told(&ear).len(), 1);
}

#[test]
fn conditions_know_which_windows_somebody_has_open() {
    let asks = |ids: &[i32], users, by_group, is_negated| {
        Setup::Condition(Condition {
            is_negated,
            check: Check::Windows(WindowCheck {
                picks: picked(ids),
                users,
                by_group,
                quantifier: Quantifier::All,
            }),
        })
    };
    let me = UserSource::Trigger;
    for (ids, users, by_group, is_negated, holds) in [
        (&[SURE][..], me, false, false, true),
        (&[NOTE], me, false, false, false),
        (&[NOTE], me, true, false, true),
        (&[ALONE], me, true, true, true),
        (&[SURE], me, false, true, false),
        // Of nobody neither is so.
        (&[SURE], UserSource::Selector, false, false, false),
        (&[SURE], UserSource::Selector, false, true, false),
    ] {
        let asked = asks(ids, users, by_group, is_negated);
        let mut stage = Stage::around(
            floor(),
            &[
                &[clicks(CARPET), windows(true, &[SURE], false)],
                &[clicks(LAMP), asked, toggles(&[LAMP])],
            ],
        );
        let (visit, ear) = enter(&mut stage.room, 2);
        click(&mut stage, visit, CARPET);
        told(&ear);
        click(&mut stage, visit, LAMP);
        let heard = told(&ear) == ["1=1"];
        assert_eq!(heard, holds, "{ids:?} {users:?} {by_group} {is_negated}");
    }
}

/// What somebody sends to set a window, which is all in order for this hotel.
fn sets(visit: VisitId, id: i32, window: &Window) -> WiredCommand {
    let order = Order {
        item: ItemId::new(id),
        window: Some(window.clone()),
    };
    WiredCommand::SetWindow(visit, Box::new(order), Some(Box::new(window.clone())))
}

#[test]
fn whoever_sets_boxes_sets_windows_and_those_who_have_them_open_see_no_change() {
    let stack = [clicks(CARPET), windows(true, &[SURE], true)];
    let mut stage = Stage::around(floor(), &[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    let (owner, own) = stage.enter_owner();
    click(&mut stage, visit, CARPET);
    told(&ear);

    let window = dialog(WindowKind::Confirmation, "two", "Really");
    stage.room.apply(sets(visit, SURE, &window).into());
    assert_eq!(told(&ear), ["window 101 is kept: 6"]);
    stage.room.apply(sets(owner, SURE, &window).into());
    assert_eq!(told(&own), ["window 101 is kept: 0"]);
    let entries = stage.pages.take_all();
    let is_kept = |entry: &Entry| matches!(entry, Entry::WindowSet(id, kept) if id.get() == SURE && **kept == window);
    assert!(entries.iter().any(is_kept), "{entries:?}");
    answer(&mut stage, visit, SURE, "secondary");
    assert_eq!(told(&ear), ["window 101: 7 secondary 0 v"]);

    // Only those who may look into boxes are to open the form.
    stage.room.apply(Command::Use(visit, ItemId::new(SURE)));
    stage
        .room
        .apply(WiredCommand::AskWindow(visit, ItemId::new(SURE)).into());
    assert_eq!(told(&ear), NOTHING);
    stage.room.apply(Command::Use(owner, ItemId::new(SURE)));
    stage
        .room
        .apply(WiredCommand::AskWindow(owner, ItemId::new(SURE)).into());
    let form = ["window 101 is to be set", "window 101 has 2 'two' 'Really'"];
    assert_eq!(told(&own), form);

    // A question has its name for itself, and other furniture has no window.
    let quiz = |name: &str| plain("Quiz", quiz(name));
    let other = with_window(110, at(0, 0), quiz("other"));
    let item = Box::new(Item::clone(&other.item));
    let place = Placement::Floor(at(1, 1), Direction::North);
    stage.room.apply(Command::Place(owner, item, place));
    told(&own);
    stage.room.apply(sets(owner, 110, &quiz("quiz")).into());
    stage.room.apply(sets(owner, 110, &quiz("other")).into());
    stage.room.apply(sets(owner, LAMP, &window).into());
    let answers = [
        "window 110 is kept: 24",
        "window 110 is kept: 0",
        "window 1 is kept: 7",
    ];
    assert_eq!(told(&own), answers);
}

#[test]
fn nobody_sees_to_the_words_in_a_window_that_will_not_do() {
    let order = |title: &str| Order {
        item: ItemId::new(SURE),
        window: Some(dialog(WindowKind::Confirmation, "two", title)),
    };
    let other = |_: &str| "other".to_owned();
    let clean = order(&"a".repeat(80)).worded(other).expect("it will do");
    assert_eq!(clean.title, "other");
    assert_eq!(clean.group, "two", "nobody reads that");
    let too_long = order(&"a".repeat(81));
    let looked_at = too_long.worded(|_| panic!("it is too long anyway"));
    assert_eq!(looked_at, None);

    // And the room keeps nothing that has not been seen to, though whoever sent it may say what is in windows.
    let mut stage = Stage::around(floor(), &[]);
    let (owner, own) = stage.enter_owner();
    for order in [order("Fine"), too_long] {
        let sets = WiredCommand::SetWindow(owner, Box::new(order), None);
        stage.room.apply(sets.into());
    }
    let answers = ["window 101 is kept: 6", "window 101 is kept: 2"];
    assert_eq!(told(&own), answers);
    let entries = stage.pages.take_all();
    let is_set = |entry: &Entry| matches!(entry, Entry::WindowSet(..));
    assert!(!entries.iter().any(is_set), "{entries:?}");
}

#[test]
fn a_window_goes_along_with_its_furniture() {
    let mut stage = Stage::around(floor(), &[]);
    let (owner, _) = stage.enter_owner();
    let window = dialog(WindowKind::Notification, "", "Mine");
    stage.room.apply(sets(owner, ALONE, &window).into());
    stage.pages.take_all();
    stage.room.apply(Command::PickUp(owner, ItemId::new(ALONE)));
    let entries = stage.pages.take_all();
    let taken = entries.iter().find_map(|entry| match entry {
        Entry::PickedUp(_, item) => item.window.as_deref(),
        _ => None,
    });
    assert_eq!(taken, Some(&window));
}

#[test]
fn everybody_knows_what_there_is_to_wait_for() {
    let stack = [waits(
        &[SURE],
        &["confirmation.close", "notification.close"],
    )];
    let mut stage = Stage::around(floor(), &[&stack]);
    let ear = Ear::default();
    let coming = Command::Enter(Box::new(arrival(2, 2, &ear)));
    stage.room.apply(coming);
    let here = "wired here: ; confirmation.close, notification.close is waited for\
                ; there are windows";
    assert!(news(&ear).contains(&here.to_owned()));
    let (owner, _) = stage.enter_owner();
    news(&ear);
    for id in [SURE, NOTE, ALONE, KEYS, QUIZ] {
        let heard = news(&ear).concat();
        assert!(!heard.contains("wired here"), "{heard}");
        stage.room.apply(Command::PickUp(owner, ItemId::new(id)));
    }
    let heard = news(&ear).concat();
    let here = "wired here: ; confirmation.close, notification.close is waited for";
    assert!(heard.contains(here) && !heard.contains("there are windows"));
    stage.room.apply(Command::PickUp(owner, ItemId::new(10)));
    assert!(news(&ear).contains(&"wired here: ".to_owned()));
}

#[test]
fn whoever_leaves_has_no_window_open_when_they_come_back() {
    let stack = [clicks(CARPET), windows(true, &[SURE], false)];
    let mut stage = Stage::around(floor(), &[&stack]);
    let (visit, _) = enter(&mut stage.room, 2);
    click(&mut stage, visit, CARPET);
    stage.room.apply(Command::Leave(visit));
    let ear = Ear::default();
    let mut coming = arrival(2, 2, &ear);
    coming.rights = Rights::Given;
    coming.wired = WiredPass {
        may_look: true,
        may_set: Sway::Nothing,
        ..WiredPass::default()
    };
    stage.room.apply(Command::Enter(Box::new(coming)));
    told(&ear);
    answer(&mut stage, visit, SURE, "primary");
    assert_eq!(told(&ear), ["window 101: 7 primary 1 v"]);
    stage
        .room
        .apply(sets(visit, SURE, &dialog(WindowKind::Confirmation, "", "No")).into());
    assert_eq!(told(&ear), ["window 101 is kept: 6"]);
}

/// Windows are only ever picked.
#[test]
fn a_box_about_windows_forgets_what_is_gone() {
    let deed = Setup::fresh(windows(true, &[], false).kind());
    let Setup::Effect(effect) = deed else {
        panic!("it is an effect");
    };
    let Deed::Window(deed) = effect.deed else {
        panic!("it is about windows");
    };
    let nothing = Picks {
        source: FurniSource::Picked,
        items: Vec::new(),
    };
    assert_eq!(deed.picks, nothing);
}
