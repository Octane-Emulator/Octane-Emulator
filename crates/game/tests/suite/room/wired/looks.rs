//! Boxes that say how much is seen of furniture and people, and how they shine, and what clients are told of it.

use std::sync::Arc;

use octane_game::furniture::wired::{
    Appearance, Beat, Deed, FurniSource, Glow, Holder, Look, LookKind, Moments, Onlookers, Order,
    Setup, Subject, Trigger, UserSource, Variable, VariableWatch, Veil,
};
use octane_game::furniture::{FloorItem, WallItem, WallPlace};
use octane_game::{
    Arrangement, Census, Command, Item, ItemId, LookLimits, Rights, Settings, Understanding,
    VisitId, WiredRules,
};
use octane_runtime::Room as _;

use super::super::stage::{Ear, arrival, at, enter, numbered, settle, tick};
use super::facts::{becomes, fact, is};
use super::{CARPET, FURNITURE, LAMP, Stage, effect, news, owner, picked, piece, says, tells};

/// What everybody sees.
const EVERYBODY: Onlookers = Onlookers {
    is_everybody: true,
    users: UserSource::Trigger,
};

/// What only whoever set it off does.
const THEM: Onlookers = Onlookers {
    is_everybody: false,
    users: UserSource::Trigger,
};

fn looks(look: Look) -> Setup {
    effect(Deed::Look(Box::new(look)))
}

/// An effect that has furniture be seen less.
pub(super) fn veils(ids: &[i32], veil: Veil, seen_by: Onlookers) -> Setup {
    looks(Look {
        becomes: Appearance::Veiled { veil, seconds: 0 },
        furni: picked(ids),
        seen_by,
        ..Look::fresh(LookKind::Veil)
    })
}

/// One that has whoever set it off be seen less.
fn veils_them(veil: Veil, seen_by: Onlookers) -> Setup {
    looks(Look {
        becomes: Appearance::Veiled { veil, seconds: 0 },
        seen_by,
        is_of_people: true,
        ..Look::fresh(LookKind::Veil)
    })
}

/// One that has furniture shine, and whoever set it off if they are to as well.
fn shines(ids: &[i32], numbers: [i32; 5], seen_by: Onlookers, with_them: bool) -> Setup {
    looks(Look {
        becomes: Appearance::Glows(Glow::new(numbers)),
        furni: picked(ids),
        seen_by,
        is_of_people: with_them,
        ..Look::fresh(LookKind::Glow)
    })
}

/// Lets somebody in whose client can draw furniture that one sees less of, or cannot. They stand somewhere afterwards.
fn come_in(stage: &mut Stage, user: u8, can_draw: bool) -> (VisitId, Ear) {
    let (visit, ear) = enter(&mut stage.room, user);
    let understands = Understanding {
        veils: can_draw,
        ..Understanding::default()
    };
    stage.room.apply(Command::Understand(visit, understands));
    (visit, ear)
}

/// Two people in a room with these stacks, of whom the first can draw what is seen less.
fn two(stacks: &[&[Setup]]) -> (Stage, [(VisitId, Ear); 2]) {
    let mut stage = Stage::with(stacks);
    let one = come_in(&mut stage, 2, true);
    settle(&mut stage.room, one.0, at(1, 0));
    let other = come_in(&mut stage, 3, false);
    settle(&mut stage.room, other.0, at(1, 2));
    one.1.take();
    other.1.take();
    (stage, [one, other])
}

/// What somebody hears about looks when somebody says something, half a second after the last thing that was said.
fn told(stage: &mut Stage, visit: VisitId, key: &str, ear: &Ear) -> Vec<String> {
    stage.ticks(1, ear);
    stage.say(visit, key);
    of_looks(ear)
}

fn of_looks(ear: &Ear) -> Vec<String> {
    let is_one = |line: &String| {
        ["seen:", "furni ", "people "]
            .iter()
            .any(|start| line.starts_with(start))
    };
    news(ear).into_iter().filter(is_one).collect()
}

#[test]
fn furniture_is_seen_less_by_everybody_whose_client_can_draw_it() {
    let stacks: [&[Setup]; 2] = [
        &[
            says("dim"),
            veils(&[CARPET, LAMP], Veil::new(60, true, 2), EVERYBODY),
        ],
        &[says("whole"), veils(&[LAMP], Veil::default(), EVERYBODY)],
    ];
    let (mut stage, [(one, ear), (_, other)]) = two(&stacks);
    stage.say(one, "dim");
    // Boxes light up and lines are heard as ever; this comes before all that.
    let dimmed = "seen: 1=40 through by 2 in 400 2=40 through by 2 in 400";
    assert_eq!(news(&ear), [dimmed, "10=1 11=1", "0 says dim"]);
    assert_eq!(news(&other), ["10=1 11=1", "0 says dim"]);
    assert_eq!(
        told(&mut stage, one, "whole", &ear),
        ["seen: 1=100 by 0 in 0"]
    );
}

#[test]
fn how_long_it_takes_can_be_said() {
    let slow = |easing, seconds| {
        looks(Look {
            becomes: Appearance::Veiled {
                veil: Veil::new(100, false, easing),
                seconds,
            },
            furni: picked(&[LAMP]),
            seen_by: THEM,
            ..Look::fresh(LookKind::Veil)
        })
    };
    let stacks: [&[Setup]; 2] = [&[says("one"), slow(3, 10)], &[says("two"), slow(0, 10)]];
    let (mut stage, [(one, ear), _]) = two(&stacks);
    assert_eq!(
        told(&mut stage, one, "one", &ear),
        ["seen: 1=0 by 3 in 10000"]
    );
    assert_eq!(told(&mut stage, one, "two", &ear), ["seen: 1=0 by 0 in 0"]);
}

#[test]
fn whoever_sees_something_in_a_way_of_their_own_goes_on_doing_so() {
    let stacks: [&[Setup]; 3] = [
        &[says("mine"), veils(&[LAMP], Veil::default(), THEM)],
        &[
            says("dim"),
            veils(&[LAMP, CARPET], Veil::new(60, false, 0), EVERYBODY),
        ],
        &[says("number"), becomes(fact(Holder::Furni, "@opacity"), 10)],
    ];
    let mut stage = Stage::with(&stacks);
    let (one, ear) = come_in(&mut stage, 2, true);
    settle(&mut stage.room, one, at(1, 0));
    let (_, other) = come_in(&mut stage, 3, true);
    other.take();
    assert_eq!(
        told(&mut stage, one, "mine", &ear),
        ["seen: 1=100 by 0 in 0"]
    );
    assert!(of_looks(&other).is_empty(), "nobody else hears of it");
    assert_eq!(
        told(&mut stage, one, "dim", &ear),
        ["seen: 1=100 by 0 in 0 2=40 by 0 in 0"]
    );
    assert_eq!(of_looks(&other), ["seen: 1=40 by 0 in 0 2=40 by 0 in 0"]);
    // Changing the number of it changes what everybody sees, and they do not see it that way.
    assert_eq!(
        told(&mut stage, one, "number", &ear),
        ["seen: 1=100 by 0 in 0"]
    );
    assert_eq!(of_looks(&other), ["seen: 1=10 by 0 in 0"]);
}

#[test]
fn how_much_is_seen_is_a_number_boxes_can_ask_for() {
    let opacity = || fact(Holder::Furni, "@opacity");
    let stacks: [&[Setup]; 3] = [
        &[
            says("ask"),
            is(opacity(), Order::Same, 100),
            effect(tells("whole")),
        ],
        &[
            says("ask"),
            is(opacity(), Order::Same, 0),
            effect(tells("gone")),
        ],
        // Below nothing there is nothing, and clicks go through it as before.
        &[
            says("hide"),
            veils(&[LAMP], Veil::new(5, true, 0), EVERYBODY),
            becomes(opacity(), -7),
        ],
    ];
    let mut stage = Stage::with(&stacks);
    let (visit, ear) = come_in(&mut stage, 2, true);
    let whispers = |stage: &mut Stage| {
        stage.ticks(1, &ear);
        stage.say(visit, "ask");
        let heard = news(&ear).into_iter();
        heard
            .filter(|line| line.contains("whispers"))
            .collect::<Vec<_>>()
    };
    assert_eq!(whispers(&mut stage), ["0 whispers whole"]);
    assert_eq!(
        told(&mut stage, visit, "hide", &ear),
        [
            "seen: 1=95 through by 0 in 0",
            "seen: 1=0 through by 0 in 0"
        ]
    );
    assert_eq!(whispers(&mut stage), ["0 whispers gone"]);
}

#[test]
fn a_client_that_has_just_understood_it_is_told_of_all_of_it() {
    let stacks: [&[Setup]; 2] = [
        &[
            says("dim"),
            veils(&[CARPET], Veil::new(60, false, 3), EVERYBODY),
        ],
        &[says("mine"), veils(&[LAMP], Veil::new(1, false, 3), THEM)],
    ];
    let mut stage = Stage::with(&stacks);
    let (one, ear) = enter(&mut stage.room, 2);
    settle(&mut stage.room, one, at(1, 0));
    let understands = |stage: &mut Stage, visit, veils| {
        let what = Understanding {
            veils,
            ..Understanding::default()
        };
        stage.room.apply(Command::Understand(visit, what));
    };
    ear.take();
    understands(&mut stage, one, true);
    assert_eq!(news(&ear), ["seen:"], "also if there is nothing");
    stage.say(one, "dim");
    stage.say(one, "mine");
    ear.take();
    understands(&mut stage, one, false);
    assert!(news(&ear).is_empty(), "it understands nothing");
    understands(&mut stage, one, true);
    assert_eq!(news(&ear), ["seen: 1=99 by 0 in 0 2=40 by 0 in 0"]);

    let (other, theirs) = enter(&mut stage.room, 3);
    understands(&mut stage, other, true);
    assert_eq!(news(&theirs), ["seen: 2=40 by 0 in 0"]);
}

#[test]
fn people_are_seen_less_and_furniture_is_not_with_them() {
    let stacks: [&[Setup]; 3] = [
        &[
            says("vanish"),
            veils_them(Veil::new(100, true, 1), EVERYBODY),
        ],
        &[says("mine"), veils_them(Veil::default(), THEM)],
        &[says("back"), veils_them(Veil::default(), EVERYBODY)],
    ];
    let (mut stage, [(one, ear), (other, theirs)]) = two(&stacks);
    // Any client can draw this.
    let gone = "people [0] 100% unseen, clicks go through, 1";
    assert_eq!(told(&mut stage, one, "vanish", &ear), [gone]);
    assert_eq!(of_looks(&theirs), [gone]);
    // Somebody can see who the others do not.
    assert_eq!(
        told(&mut stage, one, "mine", &ear),
        ["people [0] 0% unseen, 0"]
    );
    assert_eq!(
        told(&mut stage, one, "vanish", &ear),
        ["people [0] 0% unseen, 0"]
    );
    theirs.take();
    assert_eq!(
        told(&mut stage, other, "vanish", &theirs),
        ["people [1] 100% unseen, clicks go through, 1"]
    );
    assert_eq!(
        told(&mut stage, other, "back", &theirs),
        ["people [1] 0% unseen, 0"]
    );
}

#[test]
fn furniture_and_people_shine_together() {
    let red = [0, 50, 0xFF_0000, 0, 1];
    let stacks: [&[Setup]; 3] = [
        &[says("shine"), shines(&[LAMP, CARPET], red, EVERYBODY, true)],
        &[says("mine"), shines(&[LAMP], [4, 38, 0, 0, 0], THEM, false)],
        &[says("off"), shines(&[LAMP], [0; 5], THEM, false)],
    ];
    let (mut stage, [(one, ear), (_, theirs)]) = two(&stacks);
    let both = [
        "furni [1, 2] shines [0, 50, 16711680, 0, 1]",
        "people [0] shines [0, 50, 16711680, 0, 1]",
    ];
    assert_eq!(told(&mut stage, one, "shine", &ear), both);
    assert_eq!(of_looks(&theirs), both);
    // What is brightened is told of twice as strongly as it is set.
    let bright = "furni [1] shines [4, 76, 16777215, 1, 0]";
    assert_eq!(told(&mut stage, one, "mine", &ear), [bright]);
    assert!(of_looks(&theirs).is_empty(), "nobody else sees that");
    // Each way of shining is told of by itself.
    assert_eq!(
        told(&mut stage, one, "shine", &ear),
        [bright, "furni [2] shines [0, 50, 16711680, 0, 1]", both[1]]
    );
    // Without one of their own they see what the others do.
    assert_eq!(
        told(&mut stage, one, "off", &ear),
        ["furni [1] shines [0, 50, 16711680, 0, 1]"]
    );
}

#[test]
fn whoever_comes_in_sees_all_that_the_others_do() {
    let red = [1, 20, 0xFF_0000, 0, 1];
    let stacks: [&[Setup]; 2] = [
        &[
            says("go"),
            shines(&[LAMP], red, EVERYBODY, true),
            veils_them(Veil::new(30, false, 2), EVERYBODY),
        ],
        &[says("mine"), shines(&[CARPET], red, THEM, true)],
    ];
    let mut stage = Stage::with(&stacks);
    let ear = Ear::default();
    let hello = arrival(2, 2, &ear);
    stage.room.apply(Command::Enter(Box::new(hello)));
    assert!(of_looks(&ear).is_empty(), "there is nothing yet");
    let one = VisitId::new(2);
    settle(&mut stage.room, one, at(1, 0));
    stage.say(one, "go");
    stage.say(one, "mine");

    let ear = Ear::default();
    let hello = arrival(3, 3, &ear);
    stage.room.apply(Command::Enter(Box::new(hello)));
    let heard = ear.take();
    let looks = [
        "furni as they look: 1 shines [1, 20, 16711680, 0, 1]",
        "people as they look: 0 30% unseen, 2; 0 shines [1, 20, 16711680, 0, 1]",
    ];
    let place = |line: &str| heard.iter().position(|heard| heard == line).unwrap();
    assert_eq!(place(looks[1]), place(looks[0]) + 1);
    assert!(place("things on the floor") < place(looks[0]));
}

#[test]
fn it_is_forgotten_with_whoever_leaves_and_whatever_is_taken_away() {
    let red = [1, 20, 0xFF_0000, 0, 1];
    let stacks: [&[Setup]; 3] = [
        &[says("go"), shines(&[LAMP], red, EVERYBODY, true)],
        &[says("mine"), shines(&[CARPET], red, THEM, false)],
        &[
            says("dim"),
            veils(&[LAMP, CARPET], Veil::new(9, false, 0), EVERYBODY),
        ],
    ];
    let mut stage = Stage::with(&stacks);
    let (one, ear) = come_in(&mut stage, 2, true);
    for key in ["go", "mine", "dim"] {
        told(&mut stage, one, key, &ear);
    }
    stage.room.apply(Command::Leave(one));

    let ear = Ear::default();
    let mut owner = arrival(1, 1, &ear);
    owner.rights = Rights::Owner;
    stage.room.apply(Command::Enter(Box::new(owner)));
    let heard = of_looks(&ear);
    assert_eq!(
        heard,
        ["furni as they look: 1 shines [1, 20, 16711680, 0, 1]"]
    );
    stage
        .room
        .apply(Command::PickUp(VisitId::new(1), ItemId::new(LAMP)));
    let (other, theirs) = enter(&mut stage.room, 3);
    let what = Understanding {
        veils: true,
        ..Understanding::default()
    };
    stage.room.apply(Command::Understand(other, what));
    assert_eq!(news(&theirs), ["seen: 2=91 by 0 in 0"]);
}

#[test]
fn a_room_remembers_only_so_much() {
    let rules = WiredRules {
        looks: LookLimits {
            veils: 1,
            others: 2,
            ..LookLimits::default()
        },
        ..WiredRules::default()
    };
    let red = [1, 20, 0xFF_0000, 0, 1];
    let floor = vec![
        piece(LAMP, "default", 3, FURNITURE, 0.1),
        piece(CARPET, "default", 1, FURNITURE, 0.0),
    ];
    let both = &[CARPET, LAMP];
    let stacks: [&[Setup]; 2] = [
        &[says("dim"), veils(both, Veil::new(9, false, 0), EVERYBODY)],
        &[says("shine"), shines(both, red, EVERYBODY, true)],
    ];
    let mut stage = Stage::by(rules, floor, &stacks);
    let (visit, ear) = come_in(&mut stage, 2, true);
    assert_eq!(
        told(&mut stage, visit, "dim", &ear),
        ["seen: 1=91 by 0 in 0"]
    );
    // People shine with what is left once furniture does, which is nothing.
    assert_eq!(
        told(&mut stage, visit, "shine", &ear),
        ["furni [1, 2] shines [1, 20, 16711680, 0, 1]"]
    );
}

#[test]
fn a_packet_tells_of_no_more_than_the_hotel_says() {
    let mut rules = WiredRules::default();
    (rules.looks.veils_at_once, rules.looks.others_at_once) = (1, 1);
    let red = [1, 20, 0xFF_0000, 0, 1];
    let floor = vec![
        piece(LAMP, "default", 3, FURNITURE, 0.1),
        piece(CARPET, "default", 1, FURNITURE, 0.0),
    ];
    let both = &[CARPET, LAMP];
    let stacks: [&[Setup]; 2] = [
        &[says("dim"), veils(both, Veil::new(9, false, 0), EVERYBODY)],
        &[says("shine"), shines(both, red, EVERYBODY, true)],
    ];
    let mut stage = Stage::by(rules, floor, &stacks);
    let (visit, ear) = come_in(&mut stage, 2, true);
    assert_eq!(told(&mut stage, visit, "dim", &ear).len(), 2);
    let shining = told(&mut stage, visit, "shine", &ear);
    let furniture = shining.iter().filter(|line| line.starts_with("furni"));
    assert_eq!(furniture.count(), 2, "{shining:?}");
}

#[test]
fn what_a_room_has_no_room_to_remember_is_not_written() {
    let mut rules = WiredRules::default();
    rules.looks.veils = 1;
    let written = Trigger::Varied(VariableWatch {
        variable: Some(Variable::BuiltIn("@opacity".to_owned())),
        holder: Holder::Furni,
        moments: Moments::ALL,
        ..VariableWatch::default()
    });
    let writes = |id| {
        let what = Subject {
            furni: picked(&[id]),
            ..fact(Holder::Furni, "@opacity")
        };
        becomes(what, 40)
    };
    let stacks: [&[Setup]; 3] = [
        &[says("lamp"), writes(LAMP)],
        &[says("carpet"), writes(CARPET)],
        &[Setup::Trigger(written), effect(tells("written"))],
    ];
    let floor = vec![
        piece(LAMP, "default", 3, FURNITURE, 0.1),
        piece(CARPET, "default", 1, FURNITURE, 0.0),
    ];
    let mut stage = Stage::by(rules, floor, &stacks);
    let (visit, ear) = come_in(&mut stage, 2, true);
    let mut is_written = |key: &str| {
        stage.ticks(1, &ear);
        stage.say(visit, key);
        let heard = news(&ear);
        let is_told = heard.iter().any(|line| line.contains("30="));
        let is_seen = heard.iter().any(|line| line.starts_with("seen:"));
        assert_eq!(is_told, is_seen, "{heard:?}");
        is_told
    };
    assert!(is_written("lamp"));
    assert!(!is_written("carpet"));
    assert!(is_written("lamp"), "it is remembered already");
}

#[test]
fn only_as_much_furniture_counts_as_can_be_picked() {
    let lamps = (1..=9).map(|id| piece(id, "default", 3, FURNITURE, f64::from(id) / 10.0));
    let lamps: Vec<FloorItem> = lamps.collect();
    let mut rules = WiredRules::default();
    rules.limits.picks = 3;
    let all = [9, 8, 7, 6, 5];
    let stack = [says("dim"), veils(&all, Veil::new(9, false, 0), EVERYBODY)];
    let mut stage = Stage::by(rules, lamps, &[&stack]);
    let (visit, ear) = come_in(&mut stage, 2, true);
    assert_eq!(
        told(&mut stage, visit, "dim", &ear),
        ["seen: 5=91 by 0 in 0 6=91 by 0 in 0 7=91 by 0 in 0"]
    );
}

/// The number of a window.
pub(super) const WINDOW: i32 = 50;

/// A room with a stack, a lamp on the floor and a window on a wall.
pub(super) fn with_a_window(stack: &[Setup]) -> Stage {
    let mut floor = vec![piece(LAMP, "default", 3, FURNITURE, 0.0)];
    let mut setups = Vec::new();
    for (id, setup) in (10..).zip(stack) {
        let mut laid = piece(id, super::behaviour(setup), 1, super::STACK, 0.0);
        let mut definition = (*laid.item.definition).clone();
        definition.kind.nature = octane_game::furniture::Nature::Wired(Some(setup.kind()));
        laid.item.definition = Arc::new(definition);
        floor.push(laid);
        setups.push((ItemId::new(id), setup.clone()));
    }
    let item: Item = piece(WINDOW, "default", 2, at(0, 0), 0.0).item;
    let place = WallPlace::parse(":w=2,1 l=3,4 l").unwrap();
    let arrangement = Arrangement::new(floor, [WallItem { item, place }], false);
    let settings = Settings {
        owner: owner(),
        ..Settings::default()
    };
    let (room, pages) = numbered(1, settings, arrangement);
    Stage {
        room: room.with_wired(setups, Arc::new(Census::default())),
        pages,
    }
}

#[test]
fn what_hangs_on_a_wall_shines_and_is_seen_less_as_well() {
    let stack = [
        says("go"),
        shines(&[WINDOW, LAMP], [1, 20, 5, 0, 1], EVERYBODY, false),
        veils(&[WINDOW, LAMP], Veil::new(9, false, 0), EVERYBODY),
    ];
    let mut stage = with_a_window(&stack);
    let (visit, ear) = come_in(&mut stage, 2, true);
    assert_eq!(
        told(&mut stage, visit, "go", &ear),
        [
            "furni [-50, 1] shines [1, 20, 5, 0, 1]",
            "seen: 1=91 by 0 in 0 50 (wall)=91 by 0 in 0"
        ]
    );
}

#[test]
fn nobody_sees_it_if_it_is_for_whoever_set_it_off_and_nobody_did() {
    let red = [1, 20, 0xFF_0000, 0, 1];
    let every = |deed: Setup| [Setup::Trigger(Trigger::Every(Beat::Normal, 500)), deed];
    let signalled = Onlookers {
        is_everybody: false,
        users: UserSource::Signal,
    };
    let mut without = Look::fresh(LookKind::Glow);
    without.becomes = Appearance::Glows(Glow::new(red));
    without.furni.source = FurniSource::Trigger;
    without.seen_by = signalled;
    let them = every(shines(&[LAMP], red, THEM, false));
    let nobody = every(looks(without));
    let all = every(shines(&[LAMP], red, EVERYBODY, true));
    let mut stage = Stage::with(&[&them, &nobody, &all]);
    let (_, ear) = come_in(&mut stage, 2, true);
    ear.take();
    tick(&mut stage.room);
    // Furniture shines for everybody without anybody having done it.
    assert_eq!(of_looks(&ear), ["furni [1] shines [1, 20, 16711680, 0, 1]"]);
}
