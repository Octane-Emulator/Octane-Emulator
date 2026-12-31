//! What wired does where other things are going on: plates and gates, horses, teleporters, and the switch that has
//! it stand still.

use octane_game::furniture::wired::{
    Bidding, Check, Deed, Extra, Holder, Operand, Order, Quantifier, Setup, Subject, Trigger,
    UserSource, Variable,
};
use octane_game::furniture::{FloorItem, Kind, Owner};
use octane_game::room::pet::{Grooming, Lodging};
use octane_game::{Command, Direction, Entry, ExactSpot, ItemId, Rights, VisitId};
use octane_runtime::Room as _;

use super::super::riding::{HORSE, horse};
use super::super::stage::{Ear, arrival, at, enter, settle, tick};
use super::facts::becomes;
use super::people::{bids, freezes, pushes};
use super::{FURNITURE, LAMP, Stage, effect, news, picked, piece, says, tells, wants};

const EAST: Direction = Direction::East;
/// Beside the lamp.
const START: octane_game::Position = octane_game::Position { x: 1, y: 1 };

fn about(holder: Holder, name: &str) -> Subject {
    Subject {
        cell: None,
        variable: Some(Variable::BuiltIn(name.to_owned())),
        holder,
        furni: picked(&[LAMP]),
        users: UserSource::Trigger,
    }
}

/// Says "yes" if this has that number, once somebody asks.
fn asks(what: Subject, number: i32) -> Vec<Setup> {
    let with = Operand {
        number,
        ..Operand::default()
    };
    let check = Check::Compares {
        what,
        order: Order::Same,
        with,
        quantifier: Quantifier::default(),
    };
    vec![says("so?"), wants(false, check), effect(tells("yes"))]
}

fn is_so(stage: &mut Stage, visit: VisitId, ear: &Ear) -> bool {
    ear.take();
    stage.say(visit, "so?");
    news(ear).contains(&"0 whispers yes".to_owned())
}

/// Something of this sort where the lamp is otherwise.
fn there(kind: &str) -> FloorItem {
    piece(LAMP, kind, 2, FURNITURE, 0.0)
}

/// Somebody beside it, who has the boxes go off by saying `go`.
fn beside(thing: FloorItem, boxes: &[Setup]) -> (Stage, VisitId, Ear) {
    let boxes: Vec<Setup> = [says("go")].iter().chain(boxes).cloned().collect();
    let mut stage = Stage::around(vec![thing], &[&boxes]);
    let (visit, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, START);
    ear.take();
    (stage, visit, ear)
}

/// What is told of the lamp, or of where somebody is, in some cycles from now on.
fn told(stage: &mut Stage, ear: &Ear, cycles: usize) -> Vec<String> {
    for _ in 0..cycles {
        tick(&mut stage.room);
    }
    let mut told = ear.take();
    told.retain(|line| line.starts_with("item 1 ") || line.starts_with("0 at "));
    told
}

/// Somebody on their own horse beside the lamp, and stacks.
fn mounted(stacks: &[&[Setup]]) -> (Stage, VisitId, Ear) {
    let mut stage = Stage::around(vec![there("default")], stacks);
    stage.room = stage.room.with_pets([Lodging {
        pet: horse(false, true),
        position: at(0, 0),
        height: 0.0,
        facing: EAST,
    }]);
    let (visit, ear) = stage.enter_owner();
    let ride = Command::Groom(visit, HORSE, Grooming::Ride);
    stage.room.apply(ride);
    tick(&mut stage.room);
    assert!(ear.take().contains(&"1 wears 77".to_owned()));
    settle(&mut stage.room, visit, START);
    ear.take();
    (stage, visit, ear)
}

#[test]
fn a_plate_goes_down_under_whoever_is_pushed_onto_it_and_up_behind_them() {
    let still = Setup::Extra(Extra::Still);
    for boxes in [vec![pushes(EAST, None)], vec![pushes(EAST, None), still]] {
        let (mut stage, visit, ear) = beside(there("pressureplate"), &boxes);
        stage.say(visit, "go");
        let heard = told(&mut stage, &ear, 3);
        assert!(heard.contains(&"item 1 is 1".to_owned()), "{heard:?}");
        stage.say(visit, "go");
        let heard = told(&mut stage, &ear, 3);
        assert!(heard.contains(&"item 1 is 0".to_owned()), "{heard:?}");
    }
}

#[test]
fn a_gate_sends_back_whoever_is_pushed_into_it_and_may_not_pass() {
    let still = Setup::Extra(Extra::Still);
    for boxes in [vec![pushes(EAST, None)], vec![pushes(EAST, None), still]] {
        let (mut stage, visit, ear) = beside(there("club_gate"), &boxes);
        stage.say(visit, "go");
        let heard = told(&mut stage, &ear, 3);
        assert_eq!(heard.last().unwrap(), "0 at 1,1 facing 2 /", "{heard:?}");
        // They are free to go on, and nobody is in the gate.
        stage.room.apply(Command::Walk(visit, at(0, 1)));
        let heard = told(&mut stage, &ear, 2);
        assert!(
            heard[0].starts_with("0 at 1,1 facing 6 /mv 0,1"),
            "{heard:?}"
        );
    }
}

#[test]
fn a_trap_that_is_not_set_is_not_walked_onto() {
    let walked = |cause: Trigger, state: &str| {
        let mut trap = there("trap");
        state.clone_into(&mut trap.item.state);
        let push = [says("go"), pushes(EAST, None)];
        let trigger = [Setup::Trigger(cause), effect(tells("heard"))];
        let mut stage = Stage::around(vec![trap], &[&push, &trigger]);
        let (visit, ear) = enter(&mut stage.room, 2);
        settle(&mut stage.room, visit, START);
        ear.take();
        stage.say(visit, "go");
        let heard = stage.ticks(3, &ear).concat();
        heard.contains(&"0 whispers heard".to_owned())
    };
    assert!(!walked(Trigger::WalksOn(picked(&[LAMP])), "0"));
    assert!(walked(Trigger::WalksOn(picked(&[LAMP])), "1"));
}

#[test]
fn a_horse_slides_along_under_whoever_is_pushed() {
    let (mut stage, visit, ear) = mounted(&[&[says("go"), pushes(EAST, None)]]);
    stage.say(visit, "go");
    let heard = news(&ear);
    let rides = "1 rides to 2,1 at 1.1 in 500, 0 rides to 2,1 at 0.1 in 500";
    assert!(heard.contains(&rides.to_owned()), "{heard:?}");
    // Nobody hears where the horse is before both are there.
    tick(&mut stage.room);
    let places = |ear: &Ear| {
        let mut heard = ear.take();
        heard.retain(|line| line.contains(" facing "));
        heard
    };
    assert_eq!(places(&ear), [""; 0]);
    tick(&mut stage.room);
    assert_eq!(places(&ear), ["1 at 2,1 facing 3 /"]);
}

#[test]
fn whoever_rides_wears_what_the_saddle_has_them_wear_whatever_wired_does() {
    let (mut stage, visit, ear) = mounted(&[&[
        says("go"),
        freezes(false),
        becomes(about(Holder::User, "@effect_id"), 5),
        effect(Deed::Thaw(UserSource::Trigger)),
    ]]);
    stage.say(visit, "go");
    let heard = stage.ticks(3, &ear).concat();
    let wears = heard.iter().any(|line| line.contains(" wears "));
    assert!(!wears, "{heard:?}");
}

#[test]
fn nobody_is_told_that_they_sit_who_does_not_for_they_ride() {
    let boxes = [says("go"), bids(Bidding::Sit, "down you go")];
    let (mut stage, visit, ear) = mounted(&[&boxes]);
    stage.say(visit, "go");
    let heard = news(&ear);
    assert!(!heard.iter().any(|line| line.contains("down")), "{heard:?}");
}

#[test]
fn wired_knows_who_came_in_by_a_teleporter() {
    let came_by = |by: Option<ItemId>, method: i32, teleporter: i32| {
        let first = asks(about(Holder::User, "@room_entry.method"), method);
        let mut stage = Stage::around(vec![there("teleport")], &[&first]);
        let ear = Ear::default();
        let mut arrival = arrival(2, 2, &ear);
        arrival.by = by;
        let visit = arrival.visit;
        stage.room.apply(Command::Enter(Box::new(arrival)));
        let is_right = is_so(&mut stage, visit, &ear);

        let second = asks(about(Holder::User, "@room_entry.teleport_id"), teleporter);
        let mut other = Stage::around(vec![there("teleport")], &[&second]);
        let ear = Ear::default();
        let mut arrival = super::super::stage::arrival(2, 2, &ear);
        arrival.by = by;
        other.room.apply(Command::Enter(Box::new(arrival)));
        (is_right, is_so(&mut other, visit, &ear))
    };
    assert_eq!(came_by(None, 1, 0), (true, false), "they have come by none");
    assert_eq!(came_by(Some(ItemId::new(LAMP)), 2, LAMP), (true, true));
}

#[test]
fn a_room_that_becomes_the_home_of_a_group_says_so() {
    let mut stage = Stage::around(vec![], &[&asks(about(Holder::Room, "@group_id"), 9)]);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert!(!is_so(&mut stage, visit, &ear));
    stage.room.apply(Command::BelongTo(9));
    assert!(is_so(&mut stage, visit, &ear));
    stage.room.apply(Command::BelongTo(0));
    assert!(!is_so(&mut stage, visit, &ear));
}

#[test]
fn whoever_furniture_is_slid_away_from_has_walked_off_it() {
    let trigger = [
        Setup::Trigger(Trigger::WalksOff(picked(&[LAMP]))),
        effect(tells("off")),
    ];
    let mut carpet = there("default");
    carpet.item.definition = std::sync::Arc::new(octane_game::Definition {
        kind: Kind::named("default"),
        ..(*carpet.item.definition).clone()
    });
    let mut stage = Stage::around(vec![carpet], &[&trigger]);
    let (visit, ear) = super::super::building::enter(&mut stage.room, 1, Rights::Owner);
    settle(&mut stage.room, visit, FURNITURE);
    ear.take();
    let spot = ExactSpot {
        square: at(0, 2),
        rotation: Direction::North,
        z: 0.0,
        may_choose_height: true,
    };
    let to = Command::PutAt(visit, ItemId::new(LAMP), spot);
    stage.room.apply(to);
    let heard = news(&ear);
    assert!(heard.contains(&"0 whispers off".to_owned()), "{heard:?}");
}

#[test]
fn what_has_begun_comes_to_its_end_though_wired_is_to_stand_still() {
    let switch = piece(9, "wf_conf_wired_disable", 2, at(4, 0), 0.0);
    let thaws = effect(Deed::Thaw(UserSource::Trigger));
    let stacks: [&[Setup]; 2] = [&[says("go"), freezes(false)], &[says("on"), thaws]];
    let mut stage = Stage::around(vec![switch], &stacks);
    let (visit, ear) = super::super::building::enter(&mut stage.room, 2, Rights::Given);
    settle(&mut stage.room, visit, START);
    stage.say(visit, "go");
    stage.say(visit, "on");
    stage.room.apply(Command::Use(visit, ItemId::new(9)));
    stage.ticks(1, &ear);
    stage.room.apply(Command::Walk(visit, at(0, 1)));
    let heard = told(&mut stage, &ear, 1);
    assert!(heard[0].contains("/mv 0,1"), "{heard:?}");
}

#[test]
fn boxes_know_which_part_of_a_room_is_hidden() {
    let state = "state=1;rootX=2;rootY=0;width=3;length=1;invisibility=1;wallItems=0;invert=1";
    let so = [
        ("root_x", 2),
        ("root_y", 0),
        ("width", 3),
        ("length", 1),
        ("is_invisible_furni", 1),
        ("hiding_wallitems", 0),
        ("inverted", 1),
    ];
    for (name, number) in so {
        let mut cover = piece(LAMP, "conf_area_hide", 2, FURNITURE, 0.0);
        state.clone_into(&mut cover.item.state);
        let boxes = asks(about(Holder::Furni, &format!("~area_hide.{name}")), number);
        let mut around = Stage::around(vec![cover], &[&boxes]);
        let (visit, ear) = enter(&mut around.room, 2);
        assert!(is_so(&mut around, visit, &ear), "{name}");
    }
}

#[test]
fn boxes_know_how_somebody_has_come_in() {
    let link = octane_game::Entrance::Link;
    let door = octane_game::Entrance::Door;
    for (sent, number) in [(None, 1), (Some(door), 1), (Some(link), 3)] {
        let boxes = asks(about(Holder::User, "@room_entry.method"), number);
        let mut stage = Stage::around(Vec::new(), &[&boxes]);
        let ear = Ear::default();
        let mut coming = arrival(2, 2, &ear);
        coming.sent = sent;
        stage.room.apply(Command::Enter(Box::new(coming)));
        assert!(is_so(&mut stage, VisitId::new(2), &ear), "{sent:?}");
    }
}

#[test]
fn an_area_that_wired_moves_gives_back_what_was_built_in_it() {
    let mut area = there("buildarea");
    area.item.state = "builders=user 2".to_owned();
    let mut built = piece(3, "default", 1, FURNITURE, 0.0);
    built.item.owner = Owner {
        id: 2,
        name: "user 2".into(),
    };
    let shift = effect(Deed::Shift {
        picks: picked(&[LAMP]),
        columns: 1,
        rows: 0,
    });
    let mut stage = Stage::around(vec![area, built], &[&[says("go"), shift]]);
    let (visit, _) = enter(&mut stage.room, 2);
    settle(&mut stage.room, visit, START);
    stage.pages.take_all();
    stage.say(visit, "go");
    let entries = stage.pages.take_all();
    let is_back = |entry: &Entry| matches!(entry, Entry::Cleared(items) if items.len() == 1);
    assert!(entries.iter().any(is_back), "{entries:?}");
}
