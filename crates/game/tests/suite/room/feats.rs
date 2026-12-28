//! What people do in a room that is counted for their achievements.

use std::sync::Arc;

use polaris_game::furniture::{Cracks, FloorItem, Owner, WallPlace};
use polaris_game::room::pet::Species;
use polaris_game::{
    Arrangement, Command, Direction, FeatRules, Gear, ItemId, Keys, Lead, Placement, Rights, Room,
    Settings, VisitId,
};
use polaris_runtime::Room as _;

use super::building::{enter, item};
use super::games::{START, clock, cycle, hear, room_with, thing, use_clock, walk};
use super::pets::{pet, standing};
use super::stage::{Ear, Pages, arrival, at, furnished};

const NOTHING: [&str; 0] = [];

/// A room of user 9 with these things in it.
fn house(things: Vec<FloorItem>) -> (Room<Ear>, Pages) {
    house_with(things, Gear::default())
}

fn house_with(things: Vec<FloorItem>, gear: Gear) -> (Room<Ear>, Pages) {
    let settings = Settings {
        owner: Owner {
            id: 9,
            name: "the owner".into(),
        },
        idling: None,
        gear: Arc::new(gear),
        ..Settings::default()
    };
    furnished(settings, Arrangement::new(things, [], false))
}

/// What was counted for this achievement.
fn counted(pages: &Pages, name: &str) -> Vec<String> {
    let mut feats = pages.take_feats();
    feats.retain(|feat| feat.split(' ').nth(1) == Some(name));
    feats
}

fn put(room: &mut Room<Ear>, visit: VisitId, kind: &str, article: i32, to: (u16, u16)) {
    let id = ItemId::new(100 + i32::from(to.0) * 10 + i32::from(to.1));
    let mut item = item(kind, id, "0");
    Arc::make_mut(&mut item.definition).id = article;
    let place = Placement::Floor(at(to.0, to.1), Direction::North);
    room.apply(Command::Place(visit, Box::new(item), place));
}

#[test]
fn it_is_counted_how_much_somebody_has_in_a_room_and_how_many_different_things() {
    let (mut room, pages) = house(vec![]);
    let (one, _) = enter(&mut room, 1, Rights::Given);
    put(&mut room, one, "default", 5, (2, 0));
    let of = |count, kinds| {
        [
            format!("1 RoomDecoFurniCount ={count}"),
            format!("1 RoomDecoFurniTypeCount ={kinds}"),
        ]
    };
    assert_eq!(pages.take_feats(), of(1, 1));
    put(&mut room, one, "default", 5, (3, 0));
    assert_eq!(pages.take_feats(), of(2, 1));
    put(&mut room, one, "default", 6, (4, 0));
    assert_eq!(pages.take_feats(), of(3, 2));
}

#[test]
fn some_things_count_for_the_owner_of_the_room_whoever_puts_them_down() {
    for (kind, name) in [
        ("blackhole", "RoomDecoHoleFurniCount"),
        ("snowboard_slope", "snowBoardBuild"),
        ("bunnyrun_field", "RbBunnyTag"),
        ("rollerskate_field", "RbTagA"),
        ("icetag_field", "TagA"),
    ] {
        let (mut room, pages) = house(vec![thing(kind, ItemId::new(50), at(4, 2), "0")]);
        let (one, _) = enter(&mut room, 1, Rights::Given);
        put(&mut room, one, kind, 5, (2, 0));
        assert_eq!(counted(&pages, name), [format!("9 {name} =2")]);
    }
}

#[test]
fn a_note_counts_for_whoever_leaves_it_and_whoever_it_is_left_to() {
    let (mut room, pages) = house(vec![]);
    let (one, _) = enter(&mut room, 1, Rights::Given);
    let (owner, _) = enter(&mut room, 9, Rights::Owner);
    let place = WallPlace::parse(":w=1,1 l=1,1 r").unwrap();
    for (visit, id) in [(one, 5), (owner, 6)] {
        let note = item("postit", ItemId::new(id), "");
        room.apply(Command::Stick(visit, Box::new(note), place.clone()));
    }
    assert_eq!(
        pages.take_feats(),
        ["9 NotesReceived +1", "1 NotesLeft +1"],
        "one's own does not count"
    );
}

#[test]
fn working_out_counts_every_two_minutes() {
    let feats = FeatRules {
        workouts: [("gym_equipment".to_owned(), "Jogger".to_owned())].into(),
        counts_hosting: false,
    };
    let gear = Gear {
        feats,
        ..Gear::default()
    };
    let machine = thing("gym_equipment", ItemId::new(5), at(2, 1), "0");
    let (mut room, pages) = house_with(vec![machine], gear);
    let (one, ear) = enter(&mut room, 1, Rights::None);
    walk(&mut room, one, &[(1, 1), (2, 1)]);
    hear(&mut room, &ear, 236);
    assert_eq!(pages.take_feats(), NOTHING);
    hear(&mut room, &ear, 5);
    assert_eq!(pages.take_feats(), ["1 Jogger +1"]);
    hear(&mut room, &ear, 240);
    assert_eq!(pages.take_feats(), ["1 Jogger +1"]);
    walk(&mut room, one, &[(1, 1)]);
    hear(&mut room, &ear, 300);
    assert_eq!(pages.take_feats(), NOTHING);
}

#[test]
fn whoever_has_others_in_their_room_gets_further_each_minute_if_that_counts() {
    for counts_hosting in [false, true] {
        let feats = FeatRules {
            counts_hosting,
            ..FeatRules::default()
        };
        let gear = Gear {
            feats,
            ..Gear::default()
        };
        let (mut room, pages) = house_with(vec![], gear);
        let (_, ear) = enter(&mut room, 9, Rights::Owner);
        hear(&mut room, &ear, 121);
        assert_eq!(pages.take_feats(), NOTHING, "they do not count themselves");
        enter(&mut room, 1, Rights::None);
        enter(&mut room, 2, Rights::None);
        hear(&mut room, &ear, 120);
        assert_eq!(pages.take_feats(), NOTHING);
        hear(&mut room, &ear, 1);
        let right = ["9 RoomDecoHosting +2"];
        assert_eq!(pages.take_feats(), right[..usize::from(counts_hosting)]);
    }
}

#[test]
fn it_is_counted_how_long_people_skate_but_not_how_long_they_run_on_grass() {
    for (kind, right) in [
        ("icetag_field", &["1 TagC 11s"][..]),
        ("rollerskate_field", &["1 RbTagC 11s"]),
        ("bunnyrun_field", &[]),
    ] {
        let (mut room, pages) = room_with(vec![thing(kind, ItemId::new(5), at(2, 1), "")]);
        let (one, ear) = enter(&mut room, 1, Rights::None);
        walk(&mut room, one, &[(1, 1), (2, 1)]);
        hear(&mut room, &ear, 20);
        walk(&mut room, one, &[(1, 1)]);
        assert_eq!(pages.take_feats(), right);
    }
}

#[test]
fn a_goal_counts_for_whoever_scores_it_and_for_the_owner_of_the_room() {
    for (by, right) in [
        (
            1,
            &["1 FootballGoalScored +1", "9 FootballGoalScoredInRoom +1"][..],
        ),
        (9, &["9 FootballGoalScored +1"]),
    ] {
        let mut goal = thing("football_goal_red", ItemId::new(7), at(3, 1), "");
        goal.rotation = Direction::West;
        let ball = thing("football", ItemId::new(6), at(2, 1), "0");
        let (mut room, pages) = house(vec![goal, ball]);
        let (one, _) = enter(&mut room, by, Rights::None);
        walk(&mut room, one, &[(1, 1)]);
        room.apply(Command::Walk(one, at(2, 1)));
        cycle(&mut room);
        cycle(&mut room);
        assert_eq!(pages.take_feats(), right);
    }
}

#[test]
fn a_round_of_banzai_counts_once_it_is_over() {
    let things = vec![
        clock("30\t30"),
        thing("battlebanzai_gate_red", ItemId::new(2), at(1, 2), ""),
        thing("battlebanzai_gate_blue", ItemId::new(3), at(1, 0), ""),
        thing("battlebanzai_tile", ItemId::new(20), at(2, 1), "0"),
        thing("battlebanzai_tile", ItemId::new(21), at(4, 1), "0"),
    ];
    let (mut room, pages) = house(things);
    let (one, _) = enter(&mut room, 1, Rights::Given);
    walk(&mut room, one, &[(1, 2), (2, 2), (3, 2)]);
    let (two, ear) = enter(&mut room, 2, Rights::None);
    walk(&mut room, two, &[(1, 0), (2, 0)]);
    use_clock(&mut room, one, START);
    walk(
        &mut room,
        one,
        &[(2, 1), (3, 1), (2, 1), (3, 1), (2, 1), (3, 2)],
    );
    let feats = pages.take_feats();
    assert_eq!(feats, ["1 BattleBallTilesLocked +1"]);

    // Whoever leaves before it is over has not played it.
    walk(&mut room, two, &[(1, 1)]);
    hear(&mut room, &ear, 60);
    let points = pages.take_feats();
    let [player, winner, author, experience] = &points[..] else {
        panic!("four things count: {points:?}")
    };
    assert_eq!(player, "1 BattleBallPlayer +1");
    assert_eq!(winner, "1 BattleBallWinner +1");
    assert!(author.starts_with("9 GameAuthorExperience +") && author.ends_with(" if here"));
    assert_eq!(experience, "1 GamePlayerExperience +1");

    walk(&mut room, one, &[(2, 2), (1, 2)]);
    assert_eq!(pages.take_feats(), ["1 GamePlayed +1"]);
    walk(&mut room, one, &[(1, 1), (1, 2)]);
    walk(&mut room, one, &[(1, 1), (1, 2)]);
    assert_eq!(pages.take_feats(), NOTHING, "it counts once");
}

#[test]
fn what_people_do_to_things_counts_for_them() {
    let mut egg = thing("crackable", ItemId::new(5), at(1, 1), "0");
    egg.item.owner.id = 1;
    Arc::make_mut(&mut egg.item.definition).service.cracks = Some(Cracks {
        blows: 2,
        counts_for: ("EggCracker".to_owned(), "EggMaster".to_owned()),
        ..Cracks::default()
    });
    let mut rocket = thing("fireworks", ItemId::new(6), at(0, 0), "1");
    let definition = Arc::make_mut(&mut rocket.item.definition);
    definition.states = 3;
    definition.service.burns_for = 1000;
    let (mut room, pages) = house(vec![egg, rocket]);
    let (one, _) = enter(&mut room, 1, Rights::Given);
    for _ in 0..3 {
        room.apply(Command::Use(one, ItemId::new(5)));
    }
    let blow = "1 EggCracker +1";
    assert_eq!(pages.take_feats(), [blow, blow, "1 EggMaster +1"]);
    room.apply(Command::Use(one, ItemId::new(6)));
    room.apply(Command::Use(one, ItemId::new(6)));
    assert_eq!(pages.take_feats(), ["1 FireworksCharger +1"]);
}

#[test]
fn coming_by_a_hopper_for_costumes_counts() {
    let hopper = |kind: &str| {
        let mut hopper = thing(kind, ItemId::new(5), at(2, 0), "0");
        hopper.rotation = Direction::South;
        hopper
    };
    for (kind, right) in [
        ("costume_hopper", &["1 CostumeHopper +1"][..]),
        ("hopper", &[]),
    ] {
        let (mut room, pages) = house(vec![hopper(kind)]);
        let mut arrival = arrival(1, 1, &Ear::default());
        arrival.by = Some(ItemId::new(5));
        room.apply(Command::Enter(Box::new(arrival)));
        assert_eq!(pages.take_feats(), right);
    }

    let mut other = hopper("costume_hopper");
    other.item.id = ItemId::new(6);
    other.position = at(4, 0);
    let (mut room, pages) = house(vec![hopper("costume_hopper"), other]);
    let mut arrival = arrival(1, 1, &Ear::default());
    arrival.effect = 5;
    arrival.keys = Keys::default();
    let one = arrival.visit;
    room.apply(Command::Enter(Box::new(arrival)));
    walk(&mut room, one, &[(1, 1), (2, 1)]);
    room.apply(Command::Use(one, ItemId::new(5)));
    for _ in 0..5 {
        cycle(&mut room);
    }
    room.apply(Command::Lead(one, Lead::Here(ItemId::new(6))));
    for _ in 0..6 {
        cycle(&mut room);
    }
    assert_eq!(pages.take_feats(), ["1 CostumeHopper +1"]);
}

#[test]
fn a_pet_that_is_scratched_counts_for_both_and_a_gnome_for_more() {
    let gnome = [
        "1 PetRespectGiver +1",
        "2 PetRespectReceiver +1 if here",
        "1 GnomeRespectGiver +1",
        "2 GnomeRespectReceiver +1 if here",
    ];
    for (species, right) in [(26, &gnome[..]), (0, &gnome[..2])] {
        let mut pet = pet(50, 2);
        pet.species = Arc::new(Species {
            number: species,
            ..Species::clone(&pet.species)
        });
        let id = pet.id;
        let (room, pages) = house(vec![]);
        let mut room = room.with_pets(vec![standing(pet, at(2, 1))]);
        enter(&mut room, 1, Rights::None);
        room.apply(Command::PetScratched(id, 1));
        assert_eq!(pages.take_feats(), right);
    }
}

#[test]
fn something_on_a_wall_counts_as_well() {
    let (mut room, pages) = house(vec![]);
    let (one, _) = enter(&mut room, 1, Rights::Given);
    let place = WallPlace::parse(":w=1,1 l=1,1 r").unwrap();
    let poster = item("default", ItemId::new(5), "0");
    room.apply(Command::Place(
        one,
        Box::new(poster),
        Placement::Wall(place),
    ));
    let right = ["1 RoomDecoFurniCount =1", "1 RoomDecoFurniTypeCount =1"];
    assert_eq!(pages.take_feats(), right);
}
