//! People clicking people, and what boxes make of it.

use polaris_game::furniture::wired::{
    Being, Check, Deed, Happening, Message, Quantifier, Setup, Tap, Trigger, UserSource,
};
use polaris_game::{
    Command, Direction, ItemId, Licence, Order, Placement, Position, Telling, VisitId, WiredCommand,
};
use polaris_runtime::Room as _;

use super::super::riding::horse;
use super::super::stage::{Ear, at, enter, settle, tick};
use super::bots::robbie;
use super::{Stage, calls, effect, news, says, tells, wants};

/// A trigger that waits for a click on somebody.
fn tapped(blocks_menu: bool, keeps_still: bool) -> Setup {
    Setup::Trigger(Trigger::Happens(Happening::ClicksSomebody(Tap {
        blocks_menu,
        keeps_still,
    })))
}

/// A message that whoever was clicked reads.
fn tells_them(text: &str) -> Setup {
    effect(Deed::Say {
        message: Message {
            text: text.to_owned(),
            users: UserSource::Clicked,
            ..Message::default()
        },
        is_negative: false,
    })
}

/// A room with some stacks, and two people in it. The first stands at 1,0 and has the number 0 there.
struct Two {
    stage: Stage,
    first: VisitId,
    own: Ear,
    theirs: Ear,
}

impl Two {
    fn with(stacks: &[&[Setup]]) -> Self {
        let mut stage = Stage::with(stacks);
        let (first, own) = enter(&mut stage.room, 2);
        settle(&mut stage.room, first, at(1, 0));
        let (_, theirs) = enter(&mut stage.room, 3);
        own.take();
        Self {
            stage,
            first,
            own,
            theirs,
        }
    }

    /// The first clicks somebody, and hears this of it.
    fn tap(&mut self, unit: i32, told: Telling) -> Vec<String> {
        let tap = WiredCommand::Tap(self.first, unit, told);
        self.stage.room.apply(tap.into());
        news(&self.own)
    }

    /// Which way the first faces once they were told to look at a square.
    fn look(&mut self, to: Position) -> String {
        self.own.take();
        self.stage.room.apply(Command::Look(self.first, to));
        tick(&mut self.stage.room);
        self.own.take().join("; ")
    }
}

#[test]
fn whoever_is_clicked_is_somebody_boxes_can_be_about() {
    let mut two = Two::with(&[&[tapped(false, false), effect(tells("me")), tells_them("you")]]);
    let heard = two.tap(1, Telling::Always);
    assert_eq!(heard, ["10=1 11=1 12=1", "0 whispers me"]);
    assert_eq!(news(&two.theirs), ["10=1 11=1 12=1", "1 whispers you"]);
}

#[test]
fn a_click_that_is_told_of_twice_sets_boxes_off_once() {
    let mut two = Two::with(&[&[tapped(true, false), tells_them("you")]]);
    let heard = two.tap(1, Telling::Always);
    assert_eq!(heard, ["10=1 11=1", "opens avatar-info/block-menu"]);
    assert_eq!(
        two.tap(1, Telling::ForMenu),
        ["menu of unit 1, opens: false:"]
    );
    // The next one is another.
    let heard = two.tap(1, Telling::ForMenu);
    assert_eq!(heard.last().unwrap(), "menu of unit 1, opens: false:");
    assert_eq!(
        news(&two.theirs)
            .iter()
            .filter(|line| line.contains("you"))
            .count(),
        2
    );
}

#[test]
fn a_box_can_keep_the_menu_shut_without_any_effect() {
    let nobody_frozen = wants(
        false,
        Check::People {
            are: Being::Frozen(0),
            users: UserSource::Trigger,
            quantifier: Quantifier::All,
        },
    );
    let mut two = Two::with(&[&[tapped(true, false)]]);
    let told = ["10=1", "menu of unit 1, opens: false:"];
    assert_eq!(two.tap(1, Telling::ForMenu), told);
    // But not where its conditions are not met.
    let mut two = Two::with(&[&[tapped(true, false), nobody_frozen]]);
    let told = ["10=1", "menu of unit 1, opens: true:"];
    assert_eq!(two.tap(1, Telling::ForMenu), told);
}

#[test]
fn any_of_several_boxes_keeps_the_menu_shut() {
    let mut two = Two::with(&[
        &[tapped(true, false)],
        &[tapped(false, true)],
        &[tapped(false, false), effect(tells("me"))],
    ]);
    let heard = two.tap(1, Telling::Always);
    assert!(heard.ends_with(&[
        "opens avatar-info/block-rotate".to_owned(),
        "opens avatar-info/block-menu".to_owned()
    ]));
}

#[test]
fn whoever_is_to_stay_as_they_are_ignores_one_look() {
    let mut two = Two::with(&[&[tapped(false, true)]]);
    let before = two.look(at(1, 2));
    assert!(before.contains("facing 4"), "{before}");
    two.tap(1, Telling::Always);
    assert_eq!(two.look(at(3, 0)), "");
    let after = two.look(at(3, 0));
    assert!(after.contains("facing 2"), "{after}");
}

#[test]
fn a_look_a_while_after_a_click_is_one_like_any_other() {
    let mut two = Two::with(&[&[tapped(false, true)]]);
    two.tap(1, Telling::Always);
    tick(&mut two.stage.room);
    tick(&mut two.stage.room);
    let after = two.look(at(3, 0));
    assert!(after.contains("facing 2"), "{after}");
}

#[test]
fn a_look_that_comes_to_nothing_anyway_uses_nothing_up() {
    let mut two = Two::with(&[&[tapped(false, true)]]);
    two.stage
        .room
        .apply(Command::Order(two.first, Order::Sleep));
    two.tap(1, Telling::Always);
    two.stage.room.apply(Command::Look(two.first, at(3, 0)));
    two.stage.room.apply(Command::PutAway(two.first));
    // They are awake now, and it is this look that comes to nothing.
    let look = two.look(at(1, 2));
    assert!(!look.contains("facing 4"), "{look}");
    let look = two.look(at(1, 2));
    assert!(look.contains("facing 4"), "{look}");
}

#[test]
fn pets_and_bots_have_menus_without_setting_anything_off() {
    let mut stage = Stage::with(&[&[tapped(true, false), effect(tells("me"))]]);
    let (owner, _) = stage.enter_owner();
    let bot = Box::new(robbie(at(2, 2)).bot);
    let place = Command::PlaceBot(owner, bot, at(2, 2), Licence::default());
    stage.room.apply(place);
    let pet = Box::new(horse(true, false));
    let place = Command::PlacePet(owner, pet, Some(at(3, 2)), Licence::default());
    stage.room.apply(place);
    settle(&mut stage.room, owner, at(1, 2));
    let (first, own) = enter(&mut stage.room, 2);
    let (_, theirs) = enter(&mut stage.room, 3);
    let mut two = Two {
        stage,
        first,
        own,
        theirs,
    };
    two.own.take();
    // The owner is 0, the bot 1 and the pet 2.
    let opens = |unit| format!("menu of unit {unit}, opens: true:");
    assert_eq!(two.tap(1, Telling::ForMenu), [opens(1)]);
    assert_eq!(two.tap(2, Telling::ForMenu), [opens(2)]);
    assert_eq!(two.tap(2, Telling::Always), [""; 0], "a pet is not clicked");
    assert_eq!(two.tap(77, Telling::Always), [""; 0], "nobody goes by that");
    assert_eq!(two.tap(77, Telling::ForMenu), [opens(77)]);
    // A bot is, and what came of it holds for its menu.
    let heard = two.tap(1, Telling::Always);
    let told = ["10=1 11=1", "3 whispers me", "opens avatar-info/block-menu"];
    assert_eq!(heard, told);
    let shut = "menu of unit 1, opens: false:";
    assert_eq!(two.tap(1, Telling::ForMenu), [shut]);
    assert_eq!(
        two.tap(1, Telling::ForMenu),
        [opens(1)],
        "that was for one click"
    );
}

#[test]
fn oneself_can_be_clicked() {
    let mut two = Two::with(&[&[tapped(false, false), tells_them("you")]]);
    assert_eq!(two.tap(0, Telling::Always), ["10=1 11=1", "0 whispers you"]);
}

#[test]
fn a_stack_that_is_called_does_not_know_who_was_clicked() {
    let mut two = Two::with(&[
        &[tapped(false, false), calls(&[20], false)],
        &[says("x"), tells_them("you"), effect(tells("me"))],
    ]);
    let heard = two.tap(1, Telling::Always);
    assert!(heard.contains(&"0 whispers me".to_owned()), "{heard:?}");
    let theirs = news(&two.theirs);
    assert!(
        !theirs.iter().any(|line| line.contains("you")),
        "{theirs:?}"
    );
}

#[test]
fn clients_ask_after_clicks_as_soon_as_a_box_waits_for_them() {
    let mut stage = Stage::with(&[&[says("x")]]);
    let (visit, ear) = stage.enter_owner();
    let mut laid = super::piece(77, "wf_trg_click_user", 1, at(3, 0), 0.0);
    laid.item.owner = super::owner();
    let spot = Placement::Floor(at(3, 0), Direction::North);
    stage
        .room
        .apply(Command::Place(visit, Box::new(laid.item), spot));
    let asks = "wired here: ; clicks are asked after";
    assert!(news(&ear).contains(&asks.to_owned()));
    // Whoever comes in later hears it as they do.
    let other = Ear::default();
    let comes = super::arrival(3, 3, &other);
    stage.room.apply(Command::Enter(Box::new(comes)));
    assert!(news(&other).contains(&asks.to_owned()));
    assert!(
        !news(&ear).contains(&asks.to_owned()),
        "and nobody else once more"
    );
    stage.room.apply(Command::PickUp(visit, ItemId::new(77)));
    let asks_no_more = "wired here: ";
    assert!(news(&ear).contains(&asks_no_more.to_owned()));
}
