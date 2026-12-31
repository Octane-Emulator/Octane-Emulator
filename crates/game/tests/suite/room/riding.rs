//! Riding horses, and jumping with them.

use std::sync::Arc;

use octane_game::furniture::FloorItem;
use octane_game::room::pet::{Grooming, Horse, Lodging, Looks, Saddle};
use octane_game::{
    Arrangement, Command, Direction, Item, ItemId, Licence, Order, Pet, PetId, Position, Rights,
    RollerRules, Room, Settings, VisitId,
};
use octane_runtime::Room as _;

use super::building::{enter, item};
use super::pets::pet;
use super::stage::{Ear, at, furnished, tick};

pub(super) const HORSE: PetId = PetId::new(50);
const THING: ItemId = ItemId::new(5);

pub(super) fn horse(is_for_all: bool, is_saddled: bool) -> Pet {
    let saddle = Saddle {
        article: 7,
        part: 9,
        palette: 0,
        effect: 77,
    };
    Pet {
        looks: Looks::Horse(Horse {
            mane: 1,
            mane_colour: 2,
            saddle: is_saddled.then_some(saddle),
            is_for_all,
        }),
        ..pet(HORSE.get(), 1)
    }
}

/// A room with a horse above the door, facing in, and this.
fn stable(horse: Pet, things: Vec<FloorItem>) -> Room<Ear> {
    stable_with(Settings::default(), horse, things)
}

fn stable_with(settings: Settings, horse: Pet, things: Vec<FloorItem>) -> Room<Ear> {
    let (room, _) = furnished(settings, Arrangement::new(things, [], false));
    room.with_pets([above_the_door(horse)])
}

fn above_the_door(horse: Pet) -> Lodging {
    Lodging {
        pet: horse,
        position: at(0, 0),
        height: 0.0,
        facing: Direction::East,
    }
}

fn ride(room: &mut Room<Ear>, visit: VisitId) {
    room.apply(Command::Groom(visit, HORSE, Grooming::Ride));
}

/// Somebody who is on the horse of user 1.
fn rider(room: &mut Room<Ear>) -> (VisitId, Ear) {
    let (one, ear) = enter(room, 1, Rights::Owner);
    ride(room, one);
    tick(room);
    assert!(ear.take().contains(&"1 wears 77".to_owned()));
    (one, ear)
}

/// What is heard in so many cycles, each by itself.
fn cycles(room: &mut Room<Ear>, ear: &Ear, count: usize) -> Vec<Vec<String>> {
    (0..count)
        .map(|_| {
            tick(room);
            ear.take()
        })
        .collect()
}

fn thing(kind: &str, size: (u16, u16), position: Position) -> FloorItem {
    let mut item: Item = item(kind, THING, "0");
    let definition = Arc::make_mut(&mut item.definition);
    (definition.width, definition.length) = size;
    definition.height = 0.0;
    FloorItem {
        item,
        position,
        rotation: Direction::East,
        z: 0.0,
    }
}

/// A fence across the way in from the door: its bar is in the middle, and it leaves the lowest row free.
fn fence() -> FloorItem {
    thing("obstacle", (2, 3), at(1, 0))
}

/// Whether the horse of user 1 has somebody get on it.
fn carries(room: &mut Room<Ear>, visit: VisitId, ear: &Ear) -> bool {
    ride(room, visit);
    let heard = cycles(room, ear, 8).concat();
    heard.iter().any(|heard| heard.ends_with(" wears 77"))
}

#[test]
fn somebody_gets_onto_their_horse_rides_it_and_gets_off() {
    let mut room = stable(horse(false, true), vec![]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    ride(&mut room, one);
    let mounted = ["1 at 0,0 facing 2 /", "1 wears 77", "0 at 0,0 facing 2 /"];
    assert_eq!(cycles(&mut room, &ear, 1), [mounted]);

    // The horse is under them all the way, one lower.
    room.apply(Command::Walk(one, at(2, 0)));
    assert_eq!(
        cycles(&mut room, &ear, 4).concat(),
        [
            "1 at 0,0 facing 2 /mv 1,0,1.0/; 0 at 0,0 facing 2 /mv 1,0,0.0/",
            "1 at 1,0 facing 2 /mv 2,0,1.0/; 0 at 1,0 facing 2 /mv 2,0,0.0/",
            "1 at 2,0 facing 2 /; 0 at 2,0 facing 2 /",
        ]
    );

    ride(&mut room, one);
    let off = ["1 wears 0", "0 at 2,0 facing 2 /", "1 at 2,0 facing 2 /"];
    assert_eq!(ear.take(), off);
    // They step aside, the first way that is free from the north on.
    assert_eq!(
        cycles(&mut room, &ear, 2).concat(),
        ["1 at 2,0 facing 2 /mv 3,0,0.0/", "1 at 3,0 facing 2 /"]
    );
}

#[test]
fn only_a_saddled_horse_is_ridden_by_its_owner_or_whoever_may_and_by_one_at_a_time() {
    let mut room = stable(horse(true, false), vec![]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    assert!(!carries(&mut room, one, &ear), "it has no saddle");

    let mut room = stable(horse(false, true), vec![]);
    let (two, ear) = enter(&mut room, 2, Rights::Given);
    assert!(!carries(&mut room, two, &ear), "it is not theirs");

    let mut room = stable(horse(true, true), vec![]);
    let (two, ear) = enter(&mut room, 2, Rights::Given);
    assert!(carries(&mut room, two, &ear));
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    assert!(!carries(&mut room, one, &ear), "somebody is on it");
    // Its owner takes it back: whoever is on it has to get off.
    room.apply(Command::Groom(one, HORSE, Grooming::OpenOrClose));
    assert!(ear.take().contains(&"1 wears 0".to_owned()));
}

#[test]
fn whoever_goes_somewhere_else_does_not_get_on() {
    let mut room = stable(horse(false, true), vec![]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Walk(one, at(4, 2)));
    cycles(&mut room, &ear, 8);
    ride(&mut room, one);
    cycles(&mut room, &ear, 1);
    room.apply(Command::Walk(one, at(4, 1)));
    let heard = cycles(&mut room, &ear, 10).concat();
    assert!(!heard.iter().any(|heard| heard.contains("wears")));
    assert!(carries(&mut room, one, &ear));
}

#[test]
fn riders_neither_sit_nor_wear_anything_else() {
    let mut chair = thing("default", (1, 1), at(2, 0));
    Arc::make_mut(&mut chair.item.definition).allows_sitting = true;
    let mut room = stable(horse(false, true), vec![chair]);
    let (one, ear) = rider(&mut room);
    for order in [
        Order::Sit,
        Order::SitDown,
        Order::LieDown,
        Order::Wear(5),
        Order::PutOnOrOff(5),
    ] {
        room.apply(Command::Order(one, order));
    }
    assert_eq!(cycles(&mut room, &ear, 1), [[""; 0]]);
    room.apply(Command::Walk(one, at(2, 0)));
    let heard = cycles(&mut room, &ear, 4).concat();
    assert_eq!(
        heard.last().map(String::as_str),
        Some("1 at 2,0 facing 2 /; 0 at 2,0 facing 2 /")
    );
}

#[test]
fn a_rider_opens_no_box_with_an_effect() {
    let mut boxed = thing("fx_box", (1, 1), at(4, 0));
    let definition = Arc::make_mut(&mut boxed.item.definition);
    definition.service.effect_on_women = 7;
    let id = boxed.item.id;
    let mut room = stable(horse(false, true), vec![boxed]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    let endowment = octane_game::Endowment {
        effect: 7,
        lasts: 0,
        from: Some(id),
    };
    let open = |room: &mut Room<Ear>| {
        room.apply(Command::Use(one, id));
        room.apply(Command::Endow(one, endowment));
        ear.take()
    };
    ride(&mut room, one);
    cycles(&mut room, &ear, 1);
    assert_eq!(open(&mut room), [""; 0]);
    // It is still there once they are on foot.
    ride(&mut room, one);
    cycles(&mut room, &ear, 2);
    let opened = ["1 wears 7", "item 5 is 1", "heights have changed"];
    assert_eq!(open(&mut room), opened);
}

#[test]
fn a_horse_that_goes_leaves_its_rider_and_one_whose_rider_goes_is_free() {
    let mut room = stable(horse(true, true), vec![]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Walk(one, at(4, 2)));
    cycles(&mut room, &ear, 8);
    let (two, heard) = enter(&mut room, 2, Rights::Given);
    assert!(carries(&mut room, two, &heard));
    ear.take();
    room.apply(Command::MovePet(one, HORSE, at(3, 2), Direction::North));
    room.apply(Command::Groom(one, HORSE, Grooming::Unsaddle(None)));
    assert_eq!(ear.take(), [""; 0], "it stays, and so does its saddle");
    room.apply(Command::Leave(two));
    assert!(carries(&mut room, one, &ear));
    room.apply(Command::TakePet(
        one,
        HORSE,
        Licence {
            without_limit: true,
            ..Licence::default()
        },
    ));
    let heard = ear.take();
    assert!(
        heard.iter().any(|heard| heard.ends_with(" wears 0")),
        "{heard:?}"
    );
    room.apply(Command::Walk(one, at(2, 2)));
    let heard = cycles(&mut room, &ear, 6).concat();
    assert!(heard.last().is_some_and(|last| last.contains("at 2,2")));
}

#[test]
fn a_roller_takes_a_horse_along_under_whoever_is_on_it() {
    let settings = Settings {
        rollers: RollerRules {
            speed: 0,
            carries: 1,
        },
        ..Settings::default()
    };
    let mut roller = thing("roller", (1, 1), at(1, 0));
    Arc::make_mut(&mut roller.item.definition).height = 0.5;
    let mut room = stable_with(settings, horse(false, true), vec![roller]);
    let (one, ear) = rider(&mut room);
    room.apply(Command::Walk(one, at(1, 0)));
    assert_eq!(
        cycles(&mut room, &ear, 4).concat(),
        [
            "1 at 0,0 facing 2 /mv 1,0,1.5/; 0 at 0,0 facing 2 /mv 1,0,0.5/",
            "0 leaps from 1,0 at 0.5 to 2,0 at 0.0",
            "1 leaps from 1,0 at 1.5 to 2,0 at 1.0",
        ]
    );
}

#[test]
fn whoever_leaps_does_so_with_their_horse() {
    let mut room = stable(horse(false, true), vec![]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Order(one, Order::Leap(true)));
    ride(&mut room, one);
    tick(&mut room);
    ear.take();
    room.apply(Command::Walk(one, at(3, 2)));
    let leapt = [
        "1 leaps from 0,0 at 1.0 to 3,2 at 1.0",
        "0 at 3,2 facing 2 /",
    ];
    assert_eq!(ear.take(), leapt);
}

#[test]
fn nobody_lies_down_on_their_horse_even_in_a_bed() {
    let mut bed = thing("bed", (2, 3), at(1, 0));
    let definition = Arc::make_mut(&mut bed.item.definition);
    (definition.allows_lying, definition.allows_walking) = (true, false);
    let mut room = stable(horse(false, true), vec![bed]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Order(one, Order::Leap(true)));
    ride(&mut room, one);
    tick(&mut room);
    room.apply(Command::Walk(one, at(1, 1)));
    let heard = ear.take().join(" ");
    assert!(heard.contains("1 leaps from 0,0 at 1.0 to 1,1"), "{heard}");
    // Neither do the two of them go from one side of it to the other.
    let told = cycles(&mut room, &ear, 4);
    let there = vec!["1 at 1,1 facing 2 /".to_owned()];
    assert_eq!(told, [there, vec![], vec![], vec![]]);
}

#[test]
fn a_horse_jumps_over_a_fence_that_it_comes_straight_at() {
    let mut room = stable(horse(false, true), vec![fence()]);
    let (one, ear) = rider(&mut room);
    room.apply(Command::Walk(one, at(4, 0)));
    assert_eq!(
        cycles(&mut room, &ear, 8),
        [
            vec!["1 at 0,0 facing 2 /mv 1,0,1.0/; 0 at 0,0 facing 2 /mv 1,0,0.0/"],
            vec![
                "item 5 is 4",
                "1 at 1,0 facing 2 /mv 3,0,1.0/; 0 at 1,0 facing 2 /mv 3,0,0.0/jmp 0/"
            ],
            vec!["1 at 3,0 facing 2 /mv 4,0,1.0/; 0 at 3,0 facing 2 /mv 4,0,0.0/"],
            vec!["1 at 4,0 facing 2 /; 0 at 4,0 facing 2 /"],
            vec![],
            vec!["item 5 is 0"],
            vec![],
            vec![],
        ]
    );
}

#[test]
fn a_jump_counts_for_the_rider_unless_the_bar_is_knocked() {
    let things = Arrangement::new(vec![fence()], [], false);
    let (room, pages) = furnished(Settings::default(), things);
    let mut room = room.with_pets([above_the_door(horse(false, true))]);
    let (one, ear) = rider(&mut room);
    for (to, jumps) in [(at(4, 0), 1), (at(0, 0), 1)] {
        room.apply(Command::Walk(one, to));
        cycles(&mut room, &ear, 10);
        let right = ["1 HorseConsecutiveJumpsCount +1", "1 HorseJumping +1"].repeat(jumps);
        assert_eq!(pages.take_feats(), right);
    }
}

#[test]
fn nobody_goes_onto_a_fence_on_foot_and_nobody_stops_at_its_bar() {
    let mut room = stable(horse(false, true), vec![fence()]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Walk(one, at(1, 1)));
    // The horse itself may.
    let heard = cycles(&mut room, &ear, 2).concat();
    assert!(!heard.iter().any(|heard| heard.starts_with("1 ")));

    let mut room = stable(horse(false, true), vec![fence()]);
    let (one, ear) = rider(&mut room);
    room.apply(Command::Walk(one, at(2, 0)));
    assert_eq!(cycles(&mut room, &ear, 2).concat(), [""; 0]);
    room.apply(Command::Walk(one, at(1, 1)));
    let heard = cycles(&mut room, &ear, 3).concat();
    let last = "1 at 1,1 facing 3 /; 0 at 1,1 facing 3 /";
    assert_eq!(heard.last().map(String::as_str), Some(last));
}

#[test]
fn whoever_comes_to_a_stop_at_the_bar_knocks_it_and_goes_on() {
    // The square behind this bar is no part of the fence.
    let fence = thing("obstacle", (2, 2), at(1, 0));
    let mut room = stable(horse(false, true), vec![fence]);
    let (one, ear) = enter(&mut room, 1, Rights::Owner);
    room.apply(Command::Order(one, Order::Leap(true)));
    ride(&mut room, one);
    tick(&mut room);
    room.apply(Command::Walk(one, at(2, 0)));
    ear.take();
    let heard = cycles(&mut room, &ear, 6).concat();
    let knocks = ["item 5 is 1", "item 5 is 2", "item 5 is 3"];
    let knocked = heard.iter().filter(|what| knocks.contains(&what.as_str()));
    assert_eq!(knocked.count(), 1, "{heard:?}");
    assert!(heard.contains(&"1 at 3,0 facing 2 /; 0 at 3,0 facing 2 /".to_owned()));
}

#[test]
fn a_fence_that_is_taken_with_everything_else_says_nothing_afterwards() {
    let mut room = stable(horse(false, true), vec![fence()]);
    let (one, ear) = rider(&mut room);
    room.apply(Command::Walk(one, at(4, 0)));
    assert!(
        cycles(&mut room, &ear, 2)
            .concat()
            .contains(&"item 5 is 4".to_owned())
    );
    room.apply(Command::PickAll(one));
    ear.take();
    let heard = cycles(&mut room, &ear, 8).concat();
    assert!(
        !heard.iter().any(|what| what.starts_with("item 5")),
        "{heard:?}"
    );
}
