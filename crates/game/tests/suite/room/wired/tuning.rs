//! Boxes that put furniture at a height, set how fast rollers go, roll dice and have the jukebox play.

use std::collections::BTreeSet;
use std::sync::Arc;

use polaris_game::furniture::wired::{
    Deed, Extra, Family, Form, FurniSource, Picks, Setup, Tuning,
};
use polaris_game::furniture::{FloorItem, Spot};
use polaris_game::{Disc, Entry, ItemId, Jukebox, RollerRules, Settings, WiredCommand};
use polaris_runtime::Room as _;

use super::super::stage::{at, enter};
use super::{CARPET, FURNITURE, LAMP, Stage, after, effect, news, owner, picked, piece, says};

/// An effect that puts furniture at some height, or back where it would stand by itself.
fn puts_at(ids: &[i32], thousandths: u16, is_back: bool) -> Setup {
    effect(Deed::Tune(Tuning::Height {
        picks: picked(ids),
        thousandths,
        is_back,
    }))
}

fn height_of(stage: &Stage, id: i32) -> f64 {
    let item = ItemId::new(id);
    let pages = stage.pages.take_all();
    let changed = pages.iter().rev().find_map(|entry| match entry {
        Entry::Changed(record) if record.id == item => match record.spot {
            Spot::Floor { z, .. } => Some(z),
            Spot::Wall(_) => None,
        },
        _ => None,
    });
    changed.expect("it has gone somewhere")
}

#[test]
fn furniture_is_put_at_a_height_and_nothing_goes_along() {
    let mut stage = Stage::with(&[&[says("up"), puts_at(&[CARPET], 2_400, false)]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "up");
    // The lamp on it stays where it is.
    assert_eq!(news(&ear), ["10=1 11=1", "moved 2", "0 says up"]);
    assert!((height_of(&stage, CARPET) - 2.4).abs() < 1e-9);

    // What is there already is left alone.
    stage.ticks(1, &ear);
    stage.say(visit, "up");
    assert_eq!(news(&ear), ["10=0 11=0", "0 says up"]);
}

#[test]
fn with_an_extra_it_slides_there_with_what_is_on_it() {
    let stack = [
        says("up"),
        puts_at(&[CARPET], 1_000, false),
        Setup::Extra(Extra::Pace(300)),
    ];
    let mut stage = Stage::with(&[&stack]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "up");
    let heard = news(&ear);
    let slides = "2 slides to 2,1 at 1.0 in 300, 1 slides to 2,1 at 1.1 in 300";
    assert!(heard.contains(&slides.to_owned()), "{heard:?}");
}

#[test]
fn furniture_that_is_put_back_does_not_climb() {
    let lamp = piece(LAMP, "default", 3, FURNITURE, 3.0);
    let carpet = piece(CARPET, "default", 1, FURNITURE, 0.0);
    let mut stage = Stage::around(
        vec![lamp, carpet],
        &[&[says("back"), puts_at(&[LAMP], 5_000, true)]],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "back");
    assert!(news(&ear).contains(&"moved 1".to_owned()));
    assert!(
        (height_of(&stage, LAMP) - 0.1).abs() < 1e-9,
        "on the carpet"
    );
    for _ in 0..3 {
        stage.ticks(1, &ear);
        stage.say(visit, "back");
        assert!(!news(&ear).contains(&"moved 1".to_owned()), "it is there");
    }
}

#[test]
fn what_stands_on_furniture_does_not_keep_it_up() {
    let below = piece(CARPET, "default", 1, FURNITURE, 2.0);
    let on_it = piece(LAMP, "default", 3, FURNITURE, 2.1);
    let mut stage = Stage::around(
        vec![below, on_it],
        &[&[says("back"), puts_at(&[CARPET], 0, true)]],
    );
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "back");
    assert!(news(&ear).contains(&"moved 2".to_owned()));
    assert!(height_of(&stage, CARPET).abs() < 1e-9);
}

/// Has some furniture on one square come down, and says how high it is then, by its numbers.
fn brought_down(floor: Vec<FloorItem>, ids: &[i32]) -> Vec<(i32, f64)> {
    let mut heights: Vec<(i32, f64)> = floor.iter().map(|it| (it.item.id.get(), it.z)).collect();
    heights.sort_by_key(|&(id, _)| id);
    let mut stage = Stage::around(floor, &[&[says("back"), puts_at(ids, 0, true)]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    // It is all done the first time.
    for is_first in [true, false] {
        stage.say(visit, "back");
        let entered = stage.pages.take_all();
        assert!(is_first || entered.is_empty(), "{entered:?}");
        for entry in entered {
            let Entry::Changed(record) = entry else {
                continue;
            };
            let Spot::Floor { z, .. } = record.spot else {
                continue;
            };
            let height = heights
                .iter_mut()
                .find(|(id, _)| *id == record.id.get())
                .unwrap();
            height.1 = z;
        }
        stage.ticks(1, &ear);
    }
    for (_, height) in &mut heights {
        *height = (*height * 1_000.0).round() / 1_000.0;
    }
    heights
}

/// Something on the square all of that is on.
fn thing(id: i32, z: f64) -> FloorItem {
    piece(id, "default", 1, FURNITURE, z)
}

/// The same, but nothing can be put on it.
fn refusing(id: i32, z: f64) -> FloorItem {
    let mut refusing = thing(id, z);
    Arc::make_mut(&mut refusing.item.definition).allows_stacking = false;
    refusing
}

#[test]
fn furniture_that_comes_down_together_is_not_held_up_by_the_rest_of_it() {
    // At one height, the one that was picked first comes first.
    let down = brought_down(vec![thing(1, 5.0), thing(2, 5.0)], &[2, 1]);
    assert_eq!(down, [(1, 0.1), (2, 0.0)]);
    let down = brought_down(vec![thing(1, 5.0), thing(2, 5.0)], &[1, 2]);
    assert_eq!(down, [(1, 0.0), (2, 0.1)]);
    // Otherwise the lowest does, however they were picked.
    let floor = vec![
        thing(1, 7.0),
        thing(2, 5.0),
        thing(3, 6.0),
        thing(4, 0.0),
        thing(5, 0.1),
    ];
    let down = brought_down(floor, &[1, 2, 3]);
    assert_eq!(down, [(1, 0.4), (2, 0.2), (3, 0.3), (4, 0.0), (5, 0.1)]);
}

#[test]
fn what_stands_on_furniture_that_is_still_to_come_down_does_not_count() {
    // The third stands on the second, and nobody has picked it.
    let floor = || vec![thing(1, 0.0), thing(2, 5.0), thing(3, 5.1)];
    let mut stage = Stage::around(floor(), &[&[says("back"), puts_at(&[1, 2], 0, true)]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "back");
    let heard = news(&ear);
    assert!(heard.contains(&"moved 2".to_owned()), "{heard:?}");
    assert!(!heard.contains(&"moved 1".to_owned()), "{heard:?}");
    assert!((height_of(&stage, 2) - 0.1).abs() < 1e-9);
}

#[test]
fn furniture_comes_down_past_what_takes_nothing_on_top() {
    // It was under it before it went up, and comes to be there again.
    let down = brought_down(vec![thing(1, 5.0), refusing(2, 0.1)], &[1]);
    assert_eq!(down, [(1, 0.0), (2, 0.1)]);
    // On the highest there that does take something.
    let floor = vec![
        thing(1, 5.0),
        thing(2, 0.0),
        thing(3, 0.1),
        refusing(4, 0.3),
    ];
    let down = brought_down(floor, &[1]);
    assert_eq!(down, [(1, 0.2), (2, 0.0), (3, 0.1), (4, 0.3)]);
    // Two of them at one height do not keep one another up. But once one is below the other, no box moves the other in any
    // way, here as elsewhere.
    for ids in [&[1][..], &[1, 2]] {
        let down = brought_down(vec![refusing(1, 5.0), refusing(2, 5.0)], ids);
        assert_eq!(down, [(1, 0.0), (2, 5.0)]);
    }
}

#[test]
fn rollers_go_by_what_a_box_says_and_the_hotel_hears_of_it_once() {
    let mut roller = piece(LAMP, "roller", 1, at(1, 0), 0.0);
    roller.rotation = polaris_game::Direction::East;
    let crate_on_it = piece(CARPET, "default", 1, at(1, 0), 0.1);
    let sets = |pace| effect(Deed::Tune(Tuning::pace(pace)));
    let settings = Settings {
        owner: owner(),
        rollers: RollerRules {
            speed: -1,
            ..RollerRules::default()
        },
        ..Settings::default()
    };
    let floor: Vec<FloorItem> = vec![roller, crate_on_it];
    let stacks: [&[Setup]; 2] = [&[says("go"), sets(0)], &[says("halt"), sets(-1)]];
    let mut stage = Stage::opened(settings, floor, &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    assert!(stage.ticks(6, &ear).concat().is_empty(), "they stand still");

    stage.say(visit, "go");
    let heard = stage.ticks(2, &ear).concat();
    let rolls = |line: &String| line.starts_with("2 rolls from 1,0");
    assert!(heard.iter().any(rolls), "{heard:?}");
    stage.say(visit, "go");
    let entered = stage.pages.take_all();
    let paces = entered.iter().filter_map(|entry| match entry {
        Entry::RollerSpeed(pace) => Some(*pace),
        _ => None,
    });
    assert_eq!(paces.collect::<Vec<_>>(), [0]);

    stage.say(visit, "halt");
    let entered = stage.pages.take_all();
    assert!(entered.contains(&Entry::RollerSpeed(-1)), "{entered:?}");
}

#[test]
fn dice_roll_for_wired_however_far_away_anybody_is() {
    let dice = piece(LAMP, "dice", 6, at(3, 2), 0.0);
    let lamp = piece(CARPET, "default", 3, FURNITURE, 0.0);
    let rolls = |delay| after(delay, Deed::Tune(Tuning::Dice(picked(&[LAMP, CARPET]))));
    let stacks: [&[Setup]; 2] = [&[says("roll"), rolls(0)], &[says("later"), rolls(1)]];
    let mut stage = Stage::around(vec![dice, lamp], &stacks);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "roll");
    assert_eq!(news(&ear), ["1=-1 10=1 11=1", "0 says roll"]);
    assert!(
        stage.pages.take_all().is_empty(),
        "it is not kept while it rolls"
    );
    stage.ticks(1, &ear);
    stage.say(visit, "roll");
    assert_eq!(news(&ear), ["10=0 11=0", "0 says roll"], "it rolls already");

    // What somebody has done counts from the next cycle, and it is over a second and a half later.
    let heard = stage.ticks(3, &ear);
    assert!(heard[..2].concat().is_empty(), "it rolls on");
    let [shown] = heard[2].as_slice() else {
        panic!("it comes to rest: {heard:?}");
    };
    let side = shown
        .strip_prefix("item 1: ")
        .unwrap()
        .parse::<i32>()
        .unwrap();
    assert!((1..=6).contains(&side));
    assert_eq!(stage.pages.take_all().len(), 1);

    // One that is begun in a cycle rolls for as long.
    stage.say(visit, "later");
    ear.take();
    let heard = stage.ticks(5, &ear);
    let rolling = heard.iter().position(|told| told == &["item 1 is -1"]);
    let rests = heard.iter().position(|told| {
        let mut told = told.iter();
        told.any(|told| told.starts_with("item 1: "))
    });
    assert_eq!((rolling, rests), (Some(1), Some(4)), "{heard:?}");
}

#[test]
fn which_dice_roll_is_said_by_where_furniture_comes_from() {
    let dice = piece(LAMP, "dice", 6, FURNITURE, 0.0);
    let unset = effect(Deed::Tune(Tuning::Dice(Picks::default())));
    let mut stage = Stage::around(vec![dice], &[&[says("roll"), unset]]);
    let (owner, ear) = stage.enter_owner();
    let mut read = |numbers: &[i32], furni_sources: &[i32], picks: &[i32]| {
        let form = Form {
            numbers: numbers.to_vec(),
            furni_sources: furni_sources.to_vec(),
            picks: picks.to_vec(),
            ..Form::default()
        };
        let form = Some(Box::new(form));
        let set = WiredCommand::SetBox(owner, ItemId::new(11), Family::Effect, form);
        stage.room.apply(set.into());
        assert_eq!(ear.take(), ["set"]);
        let entered = stage.pages.take_all();
        let read = entered.iter().find_map(|entry| match entry {
            Entry::Wired(_, setup) => match &**setup {
                Setup::Effect(effect) => match &effect.deed {
                    Deed::Tune(Tuning::Dice(picks)) => Some(picks.clone()),
                    _ => None,
                },
                _ => None,
            },
            _ => None,
        });
        read.expect("it is about dice")
    };
    let of = |source, ids: &[i32]| Picks {
        source,
        ..picked(ids)
    };
    // The number is that of the next state or the last, wherever the form says where furniture comes from.
    for number in [0, 1] {
        assert_eq!(read(&[number], &[100], &[LAMP]), picked(&[LAMP]));
        assert_eq!(read(&[number], &[200], &[]), of(FurniSource::Selector, &[]));
        assert_eq!(read(&[number], &[0], &[]), of(FurniSource::Trigger, &[]));
        // Whoever picks something means it.
        assert_eq!(read(&[number], &[0], &[LAMP]), picked(&[LAMP]));
    }
    // Where it does not, the number says it.
    assert_eq!(read(&[201], &[], &[]), of(FurniSource::Signal, &[]));
    assert_eq!(read(&[0], &[], &[]), of(FurniSource::Trigger, &[]));
    assert_eq!(read(&[], &[], &[LAMP]), picked(&[LAMP]));
}

#[test]
fn dice_do_not_roll_where_they_are_forbidden() {
    let dice = piece(LAMP, "dice", 6, FURNITURE, 0.0);
    let mut switch = piece(CARPET, "conf_dice_disable", 2, at(1, 1), 0.0);
    switch.item.state = "1".to_owned();
    let rolls = effect(Deed::Tune(Tuning::Dice(picked(&[LAMP]))));
    let mut stage = Stage::around(vec![dice, switch], &[&[says("roll"), rolls]]);
    let (visit, ear) = enter(&mut stage.room, 2);
    stage.say(visit, "roll");
    assert_eq!(news(&ear), ["10=1 11=1", "0 says roll"]);
}

#[test]
fn a_box_has_the_jukebox_play_and_stop() {
    let plays = |plays, place| effect(Deed::Tune(Tuning::music(plays, place)));
    let stacks: [&[Setup]; 2] = [&[says("play"), plays(1, 5)], &[says("stop"), plays(0, 0)]];
    let jukebox = piece(LAMP, "jukebox", 2, FURNITURE, 0.0);
    let mut stage = Stage::around(vec![jukebox], &stacks);
    let disc = |id, song| Disc {
        item: piece(id, "musicdisc", 1, at(0, 0), 0.0).item,
        song,
        lasts: 60,
        packs: BTreeSet::new(),
    };
    let (visit, ear) = enter(&mut stage.room, 2);
    let say = |stage: &mut Stage, key: &str| {
        stage.ticks(1, &ear);
        stage.say(visit, key);
        let heard = news(&ear).into_iter();
        let heard = heard.filter(|line| !line.contains('=') && !line.contains(" says "));
        heard.collect::<Vec<_>>()
    };
    assert!(say(&mut stage, "play").is_empty(), "there is nothing in it");
    stage.room = stage.room.with_music(Some(Jukebox {
        item: ItemId::new(LAMP),
        discs: vec![disc(60, 7), disc(61, 8), disc(62, 9)],
        played: None,
    }));
    assert!(say(&mut stage, "stop").is_empty(), "nothing plays");
    // Beyond the last disc it begins again: the sixth of three is the last.
    assert_eq!(
        say(&mut stage, "play"),
        ["item 1: 1", "plays 9 at 2, then 7 at 0, 0 on"]
    );
    // It begins anew if it is told so while it plays.
    assert_eq!(say(&mut stage, "play"), ["plays 9 at 2, then 7 at 0, 0 on"]);
    assert_eq!(say(&mut stage, "stop"), ["moved 1", "silence"]);
}
