//! Pets in a room, as the clients of the people there see them.

use std::collections::BTreeMap;
use std::sync::Arc;

use octane_game::furniture::{Drawing, FloorItem, Kind, Mount, Owner};
use octane_game::room::Revision;
use octane_game::room::pet::{
    Horse, Lodging, Looks, Needs, PetEntry, PetRules, Saddle, Species, Teaching, Temper, Vocal,
    Words,
};
use octane_game::{
    Answer, Arrangement, BotRule, Command, Definition, Direction, Ears, ExactSpot, Goal, Item,
    ItemId, Licence, Pet, PetId, Position, Question, Rights, Room, Settings, Status, VisitId,
    Voice,
};
use octane_runtime::{Next, Room as _};

use super::revisions::revision;
use super::stage::{Ear, Pages, arrival, at, enter, furnished, line, settle, tick};

/// Whose room it is.
const OWNER: u8 = 1;
/// Somebody whose pet comes along.
const GUEST: u8 = 2;

const REX: PetId = PetId::new(50);

/// The thing in the rooms of these tests that keeps pets from strolling, and out of the way.
const PEN: ItemId = ItemId::new(1);
/// What a pet is to do something with.
const THING: ItemId = ItemId::new(2);

/// The words the tests know, with their numbers. Each is learnt at the first level, but for the last.
const TRICKS: [(i32, &str); 21] = [
    (0, "free"),
    (1, "sit"),
    (2, "down"),
    (3, "here"),
    (5, "play dead"),
    (17, "football"),
    (6, "stay"),
    (7, "follow"),
    (9, "jump"),
    (10, "speak"),
    (11, "play"),
    (12, "silent"),
    (13, "nest"),
    (14, "drink"),
    (18, "teleport"),
    (22, "spin"),
    (24, "forward"),
    (25, "left"),
    (37, "hang"),
    (43, "eat"),
    (46, "breed"),
];

fn species() -> Species {
    let tricks = TRICKS.map(|(number, word)| Teaching {
        number,
        word: word.to_owned(),
        level: if word == "breed" { 5 } else { 1 },
        experience: 10,
        happiness: 0,
        energy: 0,
    });
    // One word for everything, so that the tests can tell them apart.
    let vocals = Vocal::ALL
        .iter()
        .map(|&vocal| (vocal, vec![vocal.key().to_lowercase()]))
        .collect::<BTreeMap<_, _>>();
    Species {
        number: 12,
        tricks: tricks.into(),
        vocals,
        ..Species::default()
    }
}

/// A pet that is content, and has nothing to say of its own accord.
pub(super) fn pet(id: i32, owner: u8) -> Pet {
    Pet {
        id: PetId::new(id),
        name: if id == REX.get() {
            "Rex".to_owned()
        } else {
            format!("pet {id}")
        },
        owner: Owner {
            id: i32::from(owner),
            name: format!("user {owner}").into(),
        },
        species: species().into(),
        breed: 1,
        colour: "FFFFFF".to_owned(),
        looks: Looks::Plain,
        needs: Needs {
            happiness: 60,
            ..Needs::default()
        },
        experience: 0,
        respect: 0,
        born: 0,
    }
}

fn feeling(needs: Needs) -> Pet {
    Pet {
        needs,
        ..pet(50, OWNER)
    }
}

pub(super) fn standing(pet: Pet, position: Position) -> Lodging {
    Lodging {
        pet,
        position,
        height: 0.0,
        facing: Direction::East,
    }
}

fn settings() -> Settings {
    Settings {
        owner: Owner {
            id: i32::from(OWNER),
            name: "user 1".into(),
        },
        ..Settings::default()
    }
}

fn furniture(
    id: ItemId,
    behaviour: &str,
    states: i32,
    state: &str,
    position: Position,
) -> FloorItem {
    let definition = Definition {
        id: id.get(),
        sprite: 10,
        name: behaviour.to_owned(),
        title: String::new(),
        mount: Mount::Floor,
        width: 1,
        length: 1,
        height: 0.0,
        heights: Vec::new(),
        allows_stacking: true,
        allows_walking: true,
        allows_sitting: false,
        allows_lying: false,
        is_invisible: false,
        states,
        kind: Kind::named(behaviour),
        service: octane_game::furniture::Service::default(),
        drawing: Drawing::default(),
    };
    FloorItem {
        item: Item {
            id,
            definition: Arc::new(definition),
            owner: Owner {
                id: i32::from(OWNER),
                name: "user 1".into(),
            },
            borrower: None,
            state: state.to_owned(),
            limited: None,
            rented_for: -1,
            allows_underpass: false,
            stage: octane_game::furniture::Stage::default(),
            leads_to: None,
            crest: None,
            colour: None,
            video: None,
            growth: None,
            chest: None,
            scores: None,
            window: None,
        },
        position,
        rotation: Direction::South,
        z: 0.0,
    }
}

fn pen() -> FloorItem {
    furniture(PEN, "conf_pet_movement_disable", 2, "1", at(4, 0))
}

/// A room with these pets and this furniture in it, and nobody else. Pets do not stroll about.
fn room_of(
    settings: Settings,
    pets: impl IntoIterator<Item = Lodging>,
    things: impl IntoIterator<Item = FloorItem>,
) -> (Room<Ear>, Pages) {
    let things = things.into_iter().chain([pen()]);
    let (room, pages) = furnished(settings, Arrangement::new(things, [], false));
    (room.with_pets(pets), pages)
}

/// Lets the owner in, who then has every right, and has them walk to a square.
fn enter_owner(room: &mut Room<Ear>, to: Position) -> (VisitId, Ear) {
    let ear = Ear::default();
    let mut arrival = arrival(i32::from(OWNER), u64::from(OWNER), &ear);
    arrival.rights = Rights::Owner;
    room.apply(Command::Enter(Box::new(arrival)));
    let visit = VisitId::new(u64::from(OWNER));
    settle(room, visit, to);
    ear.take();
    (visit, ear)
}

fn ticks(room: &mut Room<Ear>, count: u32) {
    for _ in 0..count {
        tick(room);
    }
}

fn say(room: &mut Room<Ear>, visit: VisitId, text: &str) {
    room.apply(Command::Say(visit, Box::new(line(Voice::Talk, text))));
}

/// Tells the pet something until it is in the mood for it, and gives back what is then heard of it.
fn tell(room: &mut Room<Ear>, visit: VisitId, ear: &Ear, text: &str) -> Vec<String> {
    for _ in 0..10 {
        ear.take();
        say(room, visit, text);
        let heard = of_pet(ear);
        if heard != ["0 says disobey"] {
            return heard;
        }
    }
    panic!("the pet will not {text:?}");
}

/// What a client hears of the pet, which has the first number of all in the room, and of its things.
fn of_pet(ear: &Ear) -> Vec<String> {
    let heard = ear.take();
    let of_pet = heard
        .iter()
        .flat_map(|heard| heard.split("; "))
        .filter(|heard| heard.starts_with("0 ") || heard.starts_with("item"));
    of_pet.map(str::to_owned).collect()
}

/// The owner by the door side, the pet across from them, and something for it in the far corner.
fn playground(pet: Pet, thing: Option<FloorItem>) -> (Room<Ear>, Pages, VisitId, Ear) {
    let (mut room, pages) = room_of(settings(), [standing(pet, at(3, 1))], thing);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    pages.take_pets();
    (room, pages, owner, ear)
}

fn needs(room: &mut Room<Ear>, visit: VisitId, ear: &Ear) -> String {
    let question = Question::new(None, |survey| {
        let pets = survey.pets.iter().map(|condition| {
            let needs = condition.pet.needs;
            let doing = condition.doing.unwrap_or("nothing");
            format!(
                "{doing}: {} {} {} {}",
                needs.happiness, needs.energy, needs.hunger, needs.thirst
            )
        });
        Answer::Notice(pets.collect::<Vec<_>>().join("; "))
    });
    ear.take();
    room.apply(Command::Survey(visit, question));
    let heard = ear.take().join("; ");
    heard.split_once("whispers ").unwrap().1.to_owned()
}

#[test]
fn a_newcomer_is_told_of_the_pets_before_the_people() {
    let pets = [
        standing(pet(50, OWNER), at(3, 1)),
        standing(pet(51, OWNER), at(9, 9)),
    ];
    let (mut room, _) = room_of(settings(), pets, []);
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(2, 2, &ear))));
    assert_eq!(
        ear.take(),
        [
            "heights",
            "floor",
            "pets: 2, first 50: Rex",
            "users: 1",
            // The second has no square, and stands by the door.
            "0 at 3,1 facing 2 /; 1 at 0,1 facing 2 /; 2 at 0,1 facing 2 /",
            "things on the walls",
            "things on the floor",
            "wired here: ",
        ]
    );
}

#[test]
fn pets_are_glad_to_see_their_owner() {
    let pets = [
        standing(pet(50, OWNER), at(3, 1)),
        standing(pet(51, GUEST), at(4, 2)),
    ];
    let (mut room, _) = room_of(settings(), pets, []);
    let ear = Ear::default();
    room.apply(Command::Enter(Box::new(arrival(1, 1, &ear))));
    let says = ear.take().into_iter().filter(|h| h.contains("says"));
    assert_eq!(says.collect::<Vec<_>>(), ["0 says greet_owner"]);
    assert_eq!(
        needs(&mut room, VisitId::new(1), &ear),
        "nothing: 70 100 0 0; nothing: 60 100 0 0"
    );
}

fn place(room: &mut Room<Ear>, visit: VisitId, id: i32, at: Option<Position>, licence: Licence) {
    let owner = if visit == VisitId::new(1) {
        OWNER
    } else {
        GUEST
    };
    room.apply(Command::PlacePet(
        visit,
        Box::new(pet(id, owner)),
        at,
        licence,
    ));
}

#[test]
fn the_owner_puts_a_pet_down_and_it_sits_facing_north() {
    let (mut room, pages) = room_of(settings(), [], []);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    place(&mut room, owner, 50, Some(at(3, 1)), Licence::default());
    assert_eq!(
        ear.take(),
        ["pets: 1, first 50: Rex", "1 at 3,1 facing 0 /sit 0/"]
    );
    let (entries, _) = pages.take_pets();
    let lodging = Lodging {
        facing: Direction::North,
        ..standing(pet(50, OWNER), at(3, 1))
    };
    assert_eq!(entries, [PetEntry::MovedIn(owner, Box::new(lodging))]);

    tick(&mut room);
    assert_eq!(ear.take(), ["1 at 3,1 facing 0 /"], "it gets up");
}

#[test]
fn a_pet_goes_down_in_front_of_whoever_brings_it() {
    let (mut room, _) = room_of(settings(), [], []);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    place(&mut room, owner, 50, None, Licence::default());
    assert_eq!(ear.take().last().unwrap(), "1 at 2,1 facing 0 /sit 0/");
    place(&mut room, owner, 51, None, Licence::default());
    assert_eq!(
        ear.take().last().unwrap(),
        "2 at 1,1 facing 0 /sit 0/",
        "the square in front is taken"
    );
}

#[test]
fn a_pet_is_not_put_down_anywhere() {
    let settings = Settings {
        pets: PetRules {
            limit: 1,
            ..PetRules::default()
        },
        ..settings()
    };
    let (mut room, pages) = room_of(settings, [], []);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    let (guest, guests_ear) = enter(&mut room, GUEST);
    let none = Licence::default();
    ear.take();

    place(&mut room, guest, 60, None, none);
    assert_eq!(guests_ear.take(), ["pet refused: 1"]);
    for square in [at(1, 1), at(9, 9)] {
        place(&mut room, owner, 50, Some(square), none);
        assert_eq!(ear.take(), ["pet refused: 4"], "{square:?}");
    }
    let refused = |visit, id| PetEntry::Refused(visit, PetId::new(id));
    assert_eq!(
        pages.take_pets().0,
        [refused(guest, 60), refused(owner, 50), refused(owner, 50)]
    );

    place(&mut room, owner, 50, Some(at(3, 1)), none);
    ear.take();
    place(&mut room, owner, 51, Some(at(4, 1)), none);
    assert_eq!(ear.take(), ["pet refused: 2"]);
    let any = Licence {
        anywhere: true,
        without_limit: true,
    };
    place(&mut room, guest, 60, None, any);
    assert_eq!(ear.take().first().unwrap(), "pets: 1, first 60: pet 60");
}

#[test]
fn a_guest_does_not_choose_the_square() {
    let settings = Settings {
        pets: PetRules {
            welcomes_all: true,
            ..PetRules::default()
        },
        ..settings()
    };
    let (mut room, _) = room_of(settings, [], []);
    let (guest, ear) = enter(&mut room, GUEST);
    settle(&mut room, guest, at(1, 1));
    ear.take();
    place(&mut room, guest, 60, Some(at(4, 2)), Licence::default());
    assert_eq!(ear.take().last().unwrap(), "1 at 2,1 facing 0 /sit 0/");
}

#[test]
fn a_pet_goes_home_with_its_owner_unless_it_lives_there() {
    let pets = [
        standing(pet(50, OWNER), at(3, 1)),
        standing(pet(51, GUEST), at(4, 2)),
    ];
    let (mut room, pages) = room_of(settings(), pets, []);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    let (guest, _) = enter(&mut room, GUEST);
    pages.take_pets();
    ear.take();
    room.apply(Command::Leave(guest));
    assert_eq!(ear.take(), ["removed 3", "removed 1"]);
    let (entries, _) = pages.take_pets();
    assert!(matches!(&entries[..], [PetEntry::MovedOut(pet)] if pet.id == PetId::new(51)));

    room.apply(Command::Leave(owner));
    assert_eq!(pages.take_pets().0, []);
}

#[test]
fn pets_go_home_from_a_room_that_no_longer_welcomes_them() {
    let pets = [
        standing(pet(50, OWNER), at(3, 1)),
        standing(pet(51, GUEST), at(4, 2)),
    ];
    let (mut room, pages) = room_of(settings(), pets, []);
    let (_, ear) = enter_owner(&mut room, at(1, 1));
    let (guest, _) = enter(&mut room, GUEST);
    pages.take_pets();
    ear.take();
    let as_it_is = Revision {
        owner: settings().owner,
        ..revision()
    };
    room.apply(Command::Revise(Box::new(as_it_is.clone())));
    assert_eq!(pages.take_pets().0, []);

    let revised = Revision {
        welcomes_pets: false,
        ..as_it_is
    };
    room.apply(Command::Revise(Box::new(revised)));
    assert_eq!(ear.take(), ["removed 1"]);
    let (entries, _) = pages.take_pets();
    assert!(matches!(&entries[..], [PetEntry::MovedOut(pet)] if pet.id == PetId::new(51)));

    place(&mut room, guest, 52, None, Licence::default());
    let (entries, _) = pages.take_pets();
    assert!(
        matches!(entries[..], [PetEntry::Refused(..)]),
        "{entries:?}"
    );
}

#[test]
fn whoever_has_rights_takes_a_pet_out_and_nobody_takes_too_many() {
    let pets = [
        standing(pet(50, OWNER), at(3, 1)),
        standing(pet(51, GUEST), at(4, 2)),
    ];
    let (mut room, pages) = room_of(settings(), pets, []);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    let (stranger, _) = enter(&mut room, 3);
    pages.take_pets();
    let none = Licence::default();
    let any = Licence {
        without_limit: true,
        ..none
    };

    ear.take();
    room.apply(Command::TakePet(stranger, REX, any));
    assert_eq!(pages.take_pets().0, []);
    room.apply(Command::TakePet(owner, REX, none));
    assert_eq!(pages.take_pets().0, [PetEntry::Kept(owner)]);
    assert_eq!(ear.take(), [""; 0]);

    room.apply(Command::TakePet(owner, REX, any));
    room.apply(Command::TakePet(owner, PetId::new(51), none));
    assert_eq!(ear.take(), ["removed 0", "removed 1"]);
    let (entries, _) = pages.take_pets();
    assert!(matches!(
        &entries[..],
        [PetEntry::MovedOut(_), PetEntry::MovedOut(_)]
    ));
}

#[test]
fn whoever_has_rights_sets_a_pet_down_elsewhere() {
    let (mut room, pages, owner, ear) = playground(pet(50, OWNER), None);
    let (stranger, _) = enter(&mut room, 3);
    ear.take();
    let to = |visit, x, y| Command::MovePet(visit, REX, at(x, y), Direction::North);
    room.apply(to(stranger, 4, 2));
    room.apply(to(owner, 1, 1));
    room.apply(to(owner, 9, 9));
    assert_eq!(ear.take(), [""; 0]);
    room.apply(to(owner, 4, 2));
    assert_eq!(ear.take(), ["0 at 4,2 facing 0 /"]);
    let (entries, _) = pages.take_pets();
    assert!(matches!(&entries[..], [PetEntry::Changed(l)] if l.position == at(4, 2)));

    // The square it was on is free again.
    settle(&mut room, owner, at(3, 1));
    assert_eq!(ear.take().last().unwrap(), "1 at 3,1 facing 2 /flatctrl 5/");
}

#[test]
fn one_walks_up_to_a_pet_to_scratch_it() {
    let nearly_grown = Pet {
        experience: 95,
        ..pet(50, OWNER)
    };
    let (mut room, pages, owner, ear) = playground(nearly_grown, None);
    room.apply(Command::ScratchPet(owner, REX, true));
    assert_eq!(pages.take_pets().0, [], "they are not there yet");
    ticks(&mut room, 4);
    assert_eq!(pages.take_pets().0, [PetEntry::Reached(owner, REX)]);
    room.apply(Command::ScratchPet(owner, REX, true));
    assert_eq!(pages.take_pets().0, [PetEntry::Reached(owner, REX)]);

    ear.take();
    pages.take_goals();
    room.apply(Command::PetScratched(REX, 1));
    let goals = [Goal::LevelPet, Goal::RespectPet].map(|goal| (OWNER.into(), goal));
    assert_eq!(pages.take_goals(), goals);
    assert_eq!(
        ear.take(),
        [
            "0 learns 10",
            "0 says level_up",
            "0 comes to level 2",
            "scratched 1 times"
        ]
    );
    let feats = pages.take_feats();
    assert!(feats.contains(&"1 PetLevelUp +1 if here".to_owned()));
    let (entries, _) = pages.take_pets();
    assert!(
        matches!(&entries[..], [PetEntry::Grew(_), PetEntry::Changed(l)]
            if l.pet.respect == 1 && l.pet.experience == 100 && l.pet.needs.happiness == 100)
    );
}

#[test]
fn whoever_is_sent_elsewhere_does_not_scratch_anybody() {
    let (mut room, pages, owner, _) = playground(pet(50, OWNER), None);
    room.apply(Command::ScratchPet(owner, REX, true));
    room.apply(Command::Walk(owner, at(1, 2)));
    ticks(&mut room, 6);
    room.apply(Command::Walk(owner, at(2, 1)));
    ticks(&mut room, 6);
    assert_eq!(pages.take_pets().0, []);
}

/// The room of a pet that has only just come, and its owner at the door.
fn just_come(pet: Pet, thing: Option<FloorItem>) -> (Room<Ear>, VisitId, Ear) {
    let (mut room, _) = room_of(settings(), [standing(pet, at(3, 1))], thing);
    let ear = Ear::default();
    let mut arrival = arrival(i32::from(OWNER), u64::from(OWNER), &ear);
    arrival.rights = Rights::Owner;
    room.apply(Command::Enter(Box::new(arrival)));
    ear.take();
    (room, VisitId::new(u64::from(OWNER)), ear)
}

#[test]
fn a_pet_that_has_just_come_is_no_hungrier_for_it() {
    let (mut room, owner, ear) = just_come(pet(50, OWNER), None);
    say(&mut room, owner, "rex sit");
    ticks(&mut room, 9);
    assert_eq!(needs(&mut room, owner, &ear), "SIT: 68 100 0 0");
    tick(&mut room);
    assert_eq!(needs(&mut room, owner, &ear), "SIT: 68 100 1 1");
}

#[test]
fn a_pet_shows_how_it_feels_once_it_has_been_there_for_a_while() {
    let mut happy = pet(50, OWNER);
    happy.needs.happiness = 100;
    let (mut room, _, ear) = just_come(happy, None);
    let is_in_love = |heard: Vec<String>| heard.iter().any(|h| h.contains("gst lov"));
    ticks(&mut room, 30);
    assert!(!is_in_love(ear.take()));
    tick(&mut room);
    assert!(is_in_love(ear.take()));
}

#[test]
fn a_pet_is_given_what_somebody_holds() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    room.apply(Command::GivePet(owner, REX));
    ticks(&mut room, 4);
    assert!(!ear.take().iter().any(|h| h.contains("pleased")));

    room.apply(Command::Order(owner, octane_game::Order::Hold(5)));
    ear.take();
    room.apply(Command::GivePet(owner, REX));
    assert_eq!(ear.take(), ["1 holds 0", "0 is pleased"]);
    assert_eq!(needs(&mut room, owner, &ear), "nothing: 80 100 1 1");
}

#[test]
fn a_pet_goes_by_another_name_if_its_owner_likes() {
    let (mut room, pages, owner, ear) = playground(pet(50, OWNER), None);
    let (guest, guests_ear) = enter(&mut room, GUEST);
    ear.take();
    let rename = |visit| Command::RenamePet(visit, REX, "Bella".to_owned());
    room.apply(rename(guest));
    assert_eq!(guests_ear.take(), ["renamed: 5"]);
    room.apply(rename(owner));
    assert_eq!(
        ear.take(),
        [
            "removed 0",
            "pets: 1, first 50: Bella",
            "0 at 3,1 facing 2 /",
            "renamed: 0"
        ]
    );
    let (entries, _) = pages.take_pets();
    assert!(matches!(&entries[..], [PetEntry::Changed(l)] if l.pet.name == "Bella"));

    room.apply(rename(owner));
    assert_eq!(ear.take(), ["renamed: 0"], "it is called that already");
    assert_eq!(pages.take_pets().0, []);
}

#[test]
fn a_pet_is_looked_at_and_asked_what_it_can_do() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    room.apply(Command::InspectPet(owner, REX, 1_000));
    room.apply(Command::AskPet(owner, REX));
    assert_eq!(ear.take(), ["about 50", "50 can do 20 of 21"]);
}

#[test]
fn a_pet_sits_when_it_is_told_to_and_gets_up_again() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    say(&mut room, owner, "rex  SIT");
    assert_eq!(
        ear.take(),
        [
            "1 stops typing",
            "0 says generic_neutral",
            "0 learns 10",
            "1 says rex  SIT"
        ]
    );
    tick(&mut room);
    assert_eq!(of_pet(&ear), ["0 at 3,1 facing 2 /sit 0.0/"]);
    ticks(&mut room, 6);
    assert_eq!(of_pet(&ear), [""; 0]);
    tick(&mut room);
    assert_eq!(of_pet(&ear), ["0 at 3,1 facing 2 /"]);
    assert_eq!(needs(&mut room, owner, &ear), "SIT: 68 100 1 1");
}

#[test]
fn a_pet_does_not_do_everything_it_is_told() {
    let answers = |pet: Pet, temper: Temper, text: &str| {
        let settings = Settings {
            pets: PetRules {
                temper,
                ..PetRules::default()
            },
            ..settings()
        };
        let (mut room, _) = room_of(settings, [standing(pet, at(3, 1))], []);
        let (owner, ear) = enter_owner(&mut room, at(1, 1));
        say(&mut room, owner, text);
        of_pet(&ear)
    };
    let usual = Temper::default();
    let never = Temper { obeys: 0, ..usual };
    assert_eq!(
        answers(pet(50, OWNER), usual, "Rex breed"),
        ["0 says unknown_command"]
    );
    assert_eq!(
        answers(pet(50, OWNER), never, "Rex sit"),
        ["0 says disobey"]
    );
    let restless = Temper {
        energy: 101,
        ..usual
    };
    assert_eq!(
        answers(pet(50, OWNER), restless, "Rex sit"),
        ["0 says tired"]
    );
    let moody = Temper {
        happiness: 101,
        ..usual
    };
    assert_eq!(
        answers(pet(50, OWNER), moody, "Rex sit"),
        ["0 says generic_sad"]
    );
    for text in ["Rex", "Rex fly", "Max sit", "sit"] {
        assert_eq!(answers(pet(50, OWNER), usual, text), [""; 0], "{text}");
    }
}

#[test]
fn a_pet_takes_a_moment_between_one_trick_and_the_next() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    assert!(tell(&mut room, owner, &ear, "Rex jump").contains(&"0 learns 10".to_owned()));
    assert_eq!(tell(&mut room, owner, &ear, "Rex jump"), [""; 0]);
    ticks(&mut room, 2);
    assert!(tell(&mut room, owner, &ear, "Rex jump").contains(&"0 learns 10".to_owned()));
}

#[test]
fn where_pets_mind_their_owners_only_they_still_know_their_name() {
    let settings = Settings {
        pets: PetRules {
            obey_owner_only: true,
            ..PetRules::default()
        },
        ..settings()
    };
    let (mut room, _) = room_of(settings, [standing(pet(50, OWNER), at(3, 1))], []);
    let (guest, ear) = enter(&mut room, GUEST);
    settle(&mut room, guest, at(1, 1));
    ear.take();
    say(&mut room, guest, "Rex sit");
    room.apply(Command::AskPet(guest, REX));
    assert_eq!(of_pet(&ear), [""; 0]);
    say(&mut room, guest, "rex");
    tick(&mut room);
    assert_eq!(of_pet(&ear), ["0 at 3,1 facing 6 /"]);
}

#[test]
fn people_have_their_own_words_for_tricks() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    say(&mut room, owner, "Rex seduto");
    assert_eq!(of_pet(&ear), [""; 0]);
    room.apply(Command::NameTricks(owner, Words::parse("1=Seduto")));
    say(&mut room, owner, "Rex seduto");
    assert_eq!(of_pet(&ear), ["0 says generic_neutral", "0 learns 10"]);
}

#[test]
fn a_pet_comes_follows_and_stays() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    tell(&mut room, owner, &ear, "Rex here");
    ticks(&mut room, 3);
    assert_eq!(
        of_pet(&ear).last().unwrap(),
        "0 at 2,1 facing 6 /",
        "in front of them"
    );

    tell(&mut room, owner, &ear, "Rex follow");
    settle(&mut room, owner, at(4, 2));
    assert_eq!(of_pet(&ear).last().unwrap(), "0 at 3,2 facing 2 /");
    assert!(needs(&mut room, owner, &ear).starts_with("FOLLOW: "));

    tell(&mut room, owner, &ear, "Rex stay");
    settle(&mut room, owner, at(1, 1));
    let heard = of_pet(&ear);
    assert!(!heard.iter().any(|h| h.contains("mv")), "{heard:?}");
}

#[test]
fn a_pet_no_longer_follows_somebody_who_has_left() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    let (guest, _) = enter(&mut room, GUEST);
    say(&mut room, guest, "Rex follow");
    room.apply(Command::Leave(guest));
    ear.take();
    tick(&mut room);
    assert_eq!(of_pet(&ear), ["0 says generic_sad"]);
    assert!(needs(&mut room, owner, &ear).starts_with("FREE: "));
}

#[test]
fn a_pet_turns_steps_and_appears_somewhere_else() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    tell(&mut room, owner, &ear, "Rex left");
    tick(&mut room);
    assert_eq!(of_pet(&ear).last().unwrap(), "0 at 3,1 facing 1 /");
    ticks(&mut room, 2);
    tell(&mut room, owner, &ear, "Rex forward");
    ticks(&mut room, 3);
    assert_eq!(of_pet(&ear).last().unwrap(), "0 at 4,0 facing 1 /");
    tell(&mut room, owner, &ear, "Rex teleport");
    tick(&mut room);
    assert_eq!(of_pet(&ear).last().unwrap(), "0 at 2,1 facing 1 /");
    ticks(&mut room, 2);
    tell(&mut room, owner, &ear, "Rex spin");
    let mut facing = Vec::new();
    for _ in 0..5 {
        tick(&mut room);
        facing.extend(of_pet(&ear).into_iter().filter(|h| h.contains("facing")));
    }
    let facing: Vec<_> = facing.iter().filter_map(|f| f.split(' ').nth(4)).collect();
    assert_eq!(facing, ["1", "3", "5", "7"]);
}

#[test]
fn a_silent_pet_speaks_only_when_told_to() {
    let hungry = feeling(Needs {
        happiness: 60,
        hunger: 60,
        ..Needs::default()
    });
    let (mut room, _, owner, ear) = playground(hungry, None);
    ticks(&mut room, 60);
    let is_hungry = |heard: Vec<String>| heard.contains(&"0 says hungry".to_owned());
    assert!(is_hungry(of_pet(&ear)));

    assert_eq!(tell(&mut room, owner, &ear, "Rex silent"), ["0 says muted"]);
    ticks(&mut room, 60);
    assert!(!is_hungry(of_pet(&ear)));
    tell(&mut room, owner, &ear, "Rex speak");
    ticks(&mut room, 60);
    assert!(is_hungry(of_pet(&ear)));

    let deaf = Ears {
        ignores_pets: true,
        ..Ears::default()
    };
    room.apply(Command::Hear(owner, Box::new(deaf)));
    ear.take();
    ticks(&mut room, 60);
    assert!(!is_hungry(of_pet(&ear)));
}

#[test]
fn a_pet_that_lacks_nothing_has_nothing_to_say() {
    let (mut room, _, owner, ear) = playground(
        feeling(Needs {
            happiness: 40,
            ..Needs::default()
        }),
        None,
    );
    assert_eq!(tell(&mut room, owner, &ear, "Rex speak"), ["0 learns 10"]);
}

#[test]
fn a_hungry_pet_eats_until_the_bowl_is_empty() {
    let hungry = feeling(Needs {
        happiness: 60,
        hunger: 100,
        ..Needs::default()
    });
    let bowl = furniture(THING, "pet_food", 3, "0", at(3, 2));
    let (mut room, pages, owner, ear) = playground(hungry, Some(bowl));
    // It has found its way there by itself by now, and has had both portions.
    ticks(&mut room, 60);
    pages.take_pets();
    assert!(pages.take_goals().contains(&(OWNER.into(), Goal::FeedPet)));
    assert_eq!(
        of_pet(&ear)
            .iter()
            .filter(|h| h.starts_with("item"))
            .count(),
        0
    );
    let needs = needs(&mut room, owner, &ear);
    assert!(needs.starts_with("FREE: "), "{needs}");

    room.apply(Command::Use(owner, THING));
    assert_eq!(ear.take(), [""; 0], "there is nothing left in it to use");
}

#[test]
fn eating_is_seen_by_everybody() {
    let hungry = feeling(Needs {
        happiness: 60,
        hunger: 45,
        ..Needs::default()
    });
    let bowl = furniture(THING, "pet_food", 4, "0", at(3, 2));
    let (mut room, pages, owner, ear) = playground(hungry, Some(bowl));
    tell(&mut room, owner, &ear, "Rex eat");
    tick(&mut room);
    assert_eq!(of_pet(&ear), ["0 at 3,1 facing 4 /mv 3,2,0.0/"]);
    // It begins once it is there.
    tick(&mut room);
    assert_eq!(
        of_pet(&ear),
        ["0 says eating", "item 2 is 1", "0 at 3,2 facing 4 /eat 0/"]
    );
    let (_, furniture) = pages.take_pets();
    assert_eq!(furniture, ["1"], "what is left in it is worth writing down");
    assert_eq!(pages.take_feats(), ["1 PetFeeding +40 if here"]);
    tick(&mut room);
    assert_eq!(of_pet(&ear), ["0 at 3,2 facing 4 /"], "it has had enough");
}

#[test]
fn a_bowl_of_water_is_drunk_from_and_filled() {
    let thirsty = feeling(Needs {
        happiness: 60,
        thirst: 40,
        ..Needs::default()
    });
    let bowl = furniture(THING, "pet_drink", 6, "1", at(3, 2));
    let (mut room, pages, owner, ear) = playground(thirsty, Some(bowl));
    tell(&mut room, owner, &ear, "Rex drink");
    ticks(&mut room, 4);
    assert_eq!(pages.take_feats(), ["1 PetFeeding +75 if here"]);
    let heard = of_pet(&ear);
    assert!(heard.contains(&"0 says drinking".to_owned()), "{heard:?}");
    assert!(heard.contains(&"item 2 is 0".to_owned()), "{heard:?}");
    let left = needs(&mut room, owner, &ear);
    assert!(left.starts_with("FREE: ") && left.ends_with(" 0"), "{left}");

    // Anybody may fill it, and walks up to it to do so.
    let (guest, _) = enter(&mut room, GUEST);
    ear.take();
    room.apply(Command::Use(guest, THING));
    assert!(!ear.take().contains(&"item 2 is 5".to_owned()));
    ticks(&mut room, 5);
    assert!(ear.take().contains(&"item 2 is 5".to_owned()));
}

#[test]
fn a_tired_pet_sleeps_in_its_nest_until_it_is_rested() {
    let tired = feeling(Needs {
        happiness: 60,
        energy: 50,
        ..Needs::default()
    });
    let nest = furniture(THING, "nest", 1, "0", at(3, 2));
    let (mut room, _, owner, ear) = playground(tired, Some(nest));
    tell(&mut room, owner, &ear, "Rex nest");
    ticks(&mut room, 2);
    assert_eq!(of_pet(&ear).last().unwrap(), "0 at 3,2 facing 4 /lay 0.0/");
    // The emulator has it get up here, there being no bed it knows of.
    ticks(&mut room, 3);
    assert_eq!(of_pet(&ear), [""; 0]);
    assert!(needs(&mut room, owner, &ear).starts_with("NEST: "));
    ticks(&mut room, 20);
    assert_eq!(
        of_pet(&ear),
        [
            "0 says generic_happy",
            "0 at 3,2 facing 4 /gst nrg/",
            "0 at 3,2 facing 4 /"
        ]
    );
}

/// What becomes of a pet that is called and comes across something on its way, or finds it at the end.
fn on_its_way(from: Position, feels: Needs, thing: FloorItem) -> (String, Vec<String>) {
    let pets = [standing(feeling(feels), from)];
    let (mut room, _) = room_of(settings(), pets, [thing]);
    let (owner, ear) = enter_owner(&mut room, at(1, 1));
    tell(&mut room, owner, &ear, "Rex here");
    ticks(&mut room, 4);
    let heard = of_pet(&ear);
    let does = needs(&mut room, owner, &ear);
    let (does, _) = does.split_once(':').unwrap();
    (does.to_owned(), heard)
}

#[test]
fn a_pet_stops_at_what_it_has_a_use_for() {
    let content = Needs {
        happiness: 60,
        ..Needs::default()
    };
    let rested = |energy| Needs { energy, ..content };
    let hungry = |hunger| Needs { hunger, ..content };
    let thirsty = |thirst| Needs { thirst, ..content };
    let cases = [
        (rested(80), "nest", "0", "NEST"),
        (rested(95), "nest", "0", "HERE"),
        (hungry(45), "pet_food", "0", "FREE"),
        (hungry(25), "pet_food", "0", "HERE"),
        (hungry(80), "pet_food", "3", "HERE"),
        (thirsty(25), "pet_drink", "3", "HERE"),
        (thirsty(80), "pet_drink", "0", "HERE"),
        (rested(60), "pet_toy", "0", "PLAY"),
        (rested(33), "pet_toy", "0", "HERE"),
        (rested(60), "pet_trampoline", "0", "JUMP"),
        (rested(33), "pet_trampoline", "0", "HERE"),
    ];
    for (feels, behaviour, state, expected) in cases {
        let thing = furniture(THING, behaviour, 4, state, at(2, 1));
        let (does, heard) = on_its_way(at(3, 1), feels, thing);
        assert_eq!(does, expected, "{behaviour} {state} {feels:?}: {heard:?}");
    }
}

#[test]
fn a_pet_does_not_climb_every_tree_it_passes() {
    for behaviour in ["pet_tree", "pet_trampoline"] {
        let feels = Needs::default();
        let on_the_way = furniture(THING, behaviour, 2, "0", at(3, 1));
        let (does, heard) = on_its_way(at(4, 1), feels, on_the_way);
        assert_eq!(does, "HERE", "{behaviour}: {heard:?}");
        let at_the_end = furniture(THING, behaviour, 2, "0", at(2, 1));
        let (does, heard) = on_its_way(at(4, 1), feels, at_the_end);
        assert_ne!(does, "HERE", "{behaviour}: {heard:?}");
    }
}

#[test]
fn a_pet_turns_to_the_bowl_it_eats_from() {
    let hungry = Needs {
        happiness: 60,
        hunger: 45,
        ..Needs::default()
    };
    let bowl = furniture(THING, "pet_food", 9, "0", at(2, 1));
    let (_, heard) = on_its_way(at(3, 1), hungry, bowl);
    assert!(
        heard.contains(&"0 at 2,1 facing 4 /eat 0/".to_owned()),
        "{heard:?}"
    );
}

#[test]
fn jumping_and_playing_are_fun_and_come_to_an_end() {
    for (behaviour, begins) in [("pet_trampoline", "JUMP: "), ("pet_toy", "PLAY: ")] {
        let thing = furniture(THING, behaviour, 2, "0", at(2, 1));
        let (mut room, _, owner, ear) = playground(pet(50, OWNER), Some(thing));
        tell(&mut room, owner, &ear, "Rex here");
        let before = needs(&mut room, owner, &ear);
        ticks(&mut room, 4);
        assert!(needs(&mut room, owner, &ear).starts_with(begins));
        ticks(&mut room, 26);
        let heard = of_pet(&ear);
        assert!(heard.contains(&"item 2 is 0".to_owned()), "{heard:?}");
        let happiness = |needs: &str| needs.split(' ').nth(1).unwrap().parse::<i32>().unwrap();
        let after = needs(&mut room, owner, &ear);
        assert!(after.starts_with("FREE: "), "{after}");
        assert_eq!(happiness(&after), happiness(&before) + 25);
    }
}

#[test]
fn a_pet_forgets_its_game_once_it_is_in_its_nest() {
    let toy = furniture(THING, "pet_toy", 2, "0", at(3, 2));
    for toy in [Some(toy), None] {
        // One that has seen something of the world takes long to be rested.
        let pet = Pet {
            experience: 1000,
            ..feeling(Needs {
                happiness: 60,
                energy: 45,
                ..Needs::default()
            })
        };
        let nest = furniture(ItemId::new(3), "nest", 1, "0", at(2, 2));
        let things = toy.into_iter().chain([nest]);
        let (mut room, _) = room_of(settings(), [standing(pet, at(3, 1))], things);
        let (owner, ear) = enter_owner(&mut room, at(1, 1));
        tell(&mut room, owner, &ear, "Rex play");
        ticks(&mut room, 2);
        tell(&mut room, owner, &ear, "Rex nest");
        ticks(&mut room, 28);
        let does = needs(&mut room, owner, &ear);
        assert!(does.starts_with("NEST: "), "{does}");
    }
}

#[test]
fn a_pet_that_cannot_find_its_toy_any_more_is_free_again() {
    let toy = furniture(THING, "pet_toy", 2, "0", at(1, 2));
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), Some(toy));
    tell(&mut room, owner, &ear, "Rex play");
    tick(&mut room);
    room.apply(Command::Move(owner, THING, at(4, 2), Direction::South));
    assert!(needs(&mut room, owner, &ear).starts_with("PLAY: "));
    ticks(&mut room, 4);
    let does = needs(&mut room, owner, &ear);
    assert!(does.starts_with("FREE: "), "{does}");
}

#[test]
fn a_pet_leaves_off_when_its_toy_is_put_exactly_elsewhere() {
    let toy = furniture(THING, "pet_toy", 2, "0", at(1, 2));
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), Some(toy));
    tell(&mut room, owner, &ear, "Rex play");
    let is_playing = |heard: &[String]| heard.iter().any(|line| line == "item 2 is 1");
    let mut heard = Vec::new();
    for _ in 0..20 {
        tick(&mut room);
        heard.extend(ear.take());
        if is_playing(&heard) {
            break;
        }
    }
    assert!(is_playing(&heard), "{heard:?}");
    let spot = ExactSpot {
        square: at(4, 2),
        rotation: Direction::South,
        z: 0.0,
        may_choose_height: false,
    };
    room.apply(Command::PutAt(owner, THING, spot));
    let heard = ear.take();
    assert!(heard.contains(&"item 2 is 0".to_owned()), "{heard:?}");
}

#[test]
fn a_pet_that_has_just_come_can_play_dead() {
    let (mut room, owner, ear) = just_come(pet(50, OWNER), None);
    say(&mut room, owner, "Rex play dead");
    tick(&mut room);
    let heard = of_pet(&ear);
    assert!(heard.iter().any(|h| h.contains("ded")), "{heard:?}");
}

/// What is heard of a pet with this need that nobody tells anything, for so many cycles.
fn left_alone(feels: Needs, thing: Option<FloorItem>, cycles: u32) -> (String, Vec<String>) {
    let (mut room, owner, ear) = just_come(feeling(feels), thing);
    ticks(&mut room, cycles);
    let heard = of_pet(&ear);
    let does = needs(&mut room, owner, &ear);
    let (does, _) = does.split_once(':').unwrap();
    (does.to_owned(), heard)
}

#[test]
fn a_pet_shows_what_it_needs() {
    let content = Needs {
        happiness: 60,
        ..Needs::default()
    };
    let cases = [
        (
            Needs {
                hunger: 90,
                ..content
            },
            31,
            "gst hng",
        ),
        (
            Needs {
                thirst: 90,
                ..content
            },
            31,
            "gst thr",
        ),
        (
            Needs {
                energy: 20,
                ..content
            },
            31,
            "gst trd",
        ),
        (content, 260, "gst que"),
    ];
    for (feels, cycles, face) in cases {
        let (_, heard) = left_alone(feels, None, cycles);
        assert!(heard.iter().any(|h| h.contains(face)), "{face}: {heard:?}");
    }
}

#[test]
fn a_tired_pet_does_not_lie_down_until_it_is_worn_out() {
    let tired = |energy| Needs {
        happiness: 60,
        energy,
        ..Needs::default()
    };
    assert_eq!(left_alone(tired(20), None, 3).0, "nothing");
    assert_eq!(left_alone(tired(20), None, 31).0, "DOWN");
    assert_eq!(left_alone(tired(5), None, 3).0, "DOWN");
}

#[test]
fn a_sad_pet_looks_for_a_toy_if_it_has_nothing_to_do() {
    // That its owner has come cheers it up a little.
    let sad = Needs {
        happiness: 0,
        ..Needs::default()
    };
    let toy = || furniture(THING, "pet_toy", 2, "0", at(3, 2));
    let (does, heard) = left_alone(sad, Some(toy()), 4);
    assert_eq!(does, "PLAY", "{heard:?}");
    assert!(
        heard.contains(&"0 says generic_sad".to_owned()),
        "{heard:?}"
    );

    let (mut room, owner, ear) = just_come(feeling(sad), Some(toy()));
    tell(&mut room, owner, &ear, "Rex stay");
    ticks(&mut room, 4);
    let does = needs(&mut room, owner, &ear);
    assert!(does.starts_with("STAY: "), "{does}");
}

#[test]
fn a_thirsty_pet_says_so_and_drinks() {
    let thirsty = Needs {
        happiness: 60,
        thirst: 60,
        ..Needs::default()
    };
    let bowl = furniture(THING, "pet_drink", 6, "3", at(3, 2));
    let (_, heard) = left_alone(thirsty, Some(bowl), 4);
    assert!(heard.contains(&"0 says thirsty".to_owned()), "{heard:?}");
    assert!(heard.contains(&"item 2 is 2".to_owned()), "{heard:?}");
}

#[test]
fn a_pet_stays_for_two_minutes_and_no_longer() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    tell(&mut room, owner, &ear, "Rex stay");
    ticks(&mut room, 239);
    assert!(needs(&mut room, owner, &ear).starts_with("STAY: "));
    tick(&mut room);
    assert!(needs(&mut room, owner, &ear).starts_with("nothing: "));
}

#[test]
fn walking_wears_a_pet_out() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    tell(&mut room, owner, &ear, "Rex here");
    let feels = |needs: String| -> [i32; 4] {
        let numbers = needs.split(' ').skip(1).map(|need| need.parse().unwrap());
        numbers.collect::<Vec<_>>().try_into().unwrap()
    };
    let [_, energy, hunger, thirst] = feels(needs(&mut room, owner, &ear));
    tick(&mut room);
    let [_, less, hungrier, thirstier] = feels(needs(&mut room, owner, &ear));
    assert!(less < energy, "{less} is no less than {energy}");
    assert!(hungrier > hunger && thirstier > thirst);

    // Strolling about for a good while makes it no happier either.
    ticks(&mut room, 2);
    tell(&mut room, owner, &ear, "Rex free");
    let [happiness, ..] = feels(needs(&mut room, owner, &ear));
    room.apply(Command::Use(owner, PEN));
    ticks(&mut room, 1200);
    let [less, ..] = feels(needs(&mut room, owner, &ear));
    assert!(less < happiness, "{less} is no less than {happiness}");
}

#[test]
fn a_pet_does_something_for_no_reason_now_and_then_but_not_at_once() {
    let mut whimsical = species();
    whimsical.moods.any = vec![Status::Wave];
    let whimsical = Pet {
        species: whimsical.into(),
        ..pet(50, OWNER)
    };
    let (mut room, _, ear) = just_come(whimsical, None);
    let waves = |heard: Vec<String>| heard.iter().any(|h| h.contains("wav"));
    ticks(&mut room, 59);
    assert!(!waves(ear.take()));
    ticks(&mut room, 5);
    assert!(waves(ear.take()));
}

#[test]
fn a_pet_plays_with_its_toy_and_lets_go_of_it_when_it_is_taken_away() {
    let toy = || furniture(THING, "pet_toy", 2, "1", at(3, 2));
    let (mut room, pages, owner, ear) = playground(pet(50, OWNER), Some(toy()));
    tell(&mut room, owner, &ear, "Rex play");
    ticks(&mut room, 2);
    let heard = of_pet(&ear);
    assert!(
        heard.contains(&"0 at 3,2 facing 4 /pla 0.0/".to_owned()),
        "{heard:?}"
    );
    assert!(heard.contains(&"item 2 is 1".to_owned()), "{heard:?}");
    ticks(&mut room, 26);
    let heard = of_pet(&ear);
    assert_eq!(heard[..2], ["item 2 is 0", "0 at 3,2 facing 4 /"]);
    assert!(pages.take_pets().1.is_empty(), "nobody writes that down");

    tell(&mut room, owner, &ear, "Rex play");
    tick(&mut room);
    ear.take();
    room.apply(Command::Move(owner, THING, at(4, 2), Direction::South));
    assert!(ear.take().contains(&"item 2 is 0".to_owned()));
    tick(&mut room);
    assert_eq!(of_pet(&ear), ["0 at 3,2 facing 4 /"]);
}

#[test]
fn a_dragon_hangs_from_a_tree() {
    let tree = furniture(THING, "pet_tree", 2, "0", at(3, 2));
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), Some(tree));
    say(&mut room, owner, "Rex hang");
    ticks(&mut room, 2);
    let heard = of_pet(&ear);
    assert!(
        heard.contains(&"0 at 3,2 facing 4 /hg /".to_owned()),
        "{heard:?}"
    );
    assert!(heard.contains(&"item 2 is 1".to_owned()), "{heard:?}");

    let heard = tell(&mut room, owner, &ear, "Rex free");
    assert!(heard.contains(&"item 2 is 0".to_owned()), "{heard:?}");
}

#[test]
fn any_animal_goes_to_a_tree_and_only_a_dragon_hangs_there() {
    let tree = furniture(THING, "pet_tree", 2, "0", at(3, 2));
    let mut other = pet(50, OWNER);
    other.species = Species {
        number: 37,
        ..species()
    }
    .into();
    let (mut room, _, owner, ear) = playground(other, Some(tree));
    say(&mut room, owner, "Rex hang");
    ticks(&mut room, 3);
    let heard = of_pet(&ear);
    assert!(heard.iter().any(|h| h.contains("at 3,2")), "{heard:?}");
    assert!(!heard.iter().any(|h| h.contains("hg")), "{heard:?}");
}

#[test]
fn a_tired_pet_with_a_saddle_stays_out_of_its_nest() {
    let nest = furniture(THING, "nest", 1, "0", at(3, 2));
    for (saddle, sleeps) in [(None, true), (Some(SADDLE), false)] {
        let tired = Pet {
            looks: Looks::Horse(Horse {
                mane: 1,
                mane_colour: 1,
                saddle,
                is_for_all: false,
            }),
            ..feeling(Needs {
                happiness: 60,
                energy: 20,
                ..Needs::default()
            })
        };
        let (mut room, _, _, ear) = playground(tired, Some(nest.clone()));
        ticks(&mut room, 80);
        let heard = of_pet(&ear);
        let is_down = heard.iter().any(|h| h.contains("/lay"));
        assert_eq!(is_down, sleeps, "{heard:?}");
    }
}

const SADDLE: Saddle = Saddle {
    article: 0,
    part: 9,
    palette: 0,
    effect: 77,
};

#[test]
fn a_pet_with_a_saddle_does_not_lie_down() {
    let horse = Pet {
        looks: Looks::Horse(Horse {
            mane: 1,
            mane_colour: 1,
            saddle: Some(SADDLE),
            is_for_all: false,
        }),
        ..pet(50, OWNER)
    };
    let (mut room, _, owner, ear) = playground(horse, None);
    for trick in ["sit", "down", "nest", "play dead"] {
        say(&mut room, owner, &format!("Rex {trick}"));
        tick(&mut room);
        let heard = of_pet(&ear);
        assert!(
            !heard.iter().any(|h| h.contains("learns")),
            "{trick}: {heard:?}"
        );
    }
    assert!(tell(&mut room, owner, &ear, "Rex jump").contains(&"0 learns 10".to_owned()));
}

#[test]
fn pets_stroll_unless_something_keeps_them() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    ticks(&mut room, 100);
    let moves = |ear: &Ear| of_pet(ear).iter().filter(|h| h.contains("mv")).count();
    assert_eq!(moves(&ear), 0);
    room.apply(Command::Use(owner, PEN));
    ticks(&mut room, 100);
    assert!(moves(&ear) > 0);
}

#[test]
fn time_stands_still_for_pets_where_bots_may_not_walk() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    tell(&mut room, owner, &ear, "Rex stay");
    room.apply(Command::RuleBots(BotRule::MayWalk(false)));
    let before = needs(&mut room, owner, &ear);
    ticks(&mut room, 600);
    assert_eq!(needs(&mut room, owner, &ear), before);
    room.apply(Command::RuleBots(BotRule::MayWalk(true)));
    ticks(&mut room, 600);
    assert_ne!(needs(&mut room, owner, &ear), before);
}

#[test]
fn how_pets_feel_is_written_down_now_and_then_and_at_the_end() {
    let (mut room, pages) = room_of(settings(), [standing(pet(50, OWNER), at(3, 1))], []);
    let (owner, _) = enter_owner(&mut room, at(1, 1));
    pages.take_pets();
    ticks(&mut room, 600);
    assert_eq!(pages.take_pets().0.len(), 1);
    room.apply(Command::Leave(owner));
    while tick(&mut room) == Next::Run {}
    drop(room);
    let (entries, _) = pages.take_pets();
    assert!(matches!(&entries[..], [PetEntry::Changed(l)] if l.pet.needs.hunger > 50));
}

#[test]
fn pets_learn_what_the_hotel_has_changed() {
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), None);
    let mut clever = species();
    clever.tricks.truncate(3);
    let other = Species {
        number: 1,
        ..Species::default()
    };
    room.apply(Command::KnowSpecies([other.into(), clever.into()].into()));
    room.apply(Command::AskPet(owner, REX));
    assert_eq!(ear.take(), ["50 can do 3 of 3"]);
}

fn swimmer() -> Pet {
    let species = Species {
        swims: true,
        ..species()
    };
    Pet {
        species: species.into(),
        ..pet(50, OWNER)
    }
}

/// By hand or by a trick, it is out of the water from one moment to the next.
#[test]
fn a_pet_swims_only_while_it_is_in_the_water() {
    let water = furniture(THING, "water", 1, "0", at(4, 1));
    let (mut room, _, owner, ear) = playground(swimmer(), Some(water));
    let swims = |heard: Vec<String>| heard.last().is_some_and(|last| last.contains("swm"));
    let mv = |x, y| Command::MovePet(owner, REX, at(x, y), Direction::North);
    room.apply(mv(4, 1));
    assert!(swims(of_pet(&ear)), "it is put into the water");
    room.apply(mv(3, 1));
    let heard = of_pet(&ear);
    assert!(!swims(heard.clone()) && !heard.is_empty(), "{heard:?}");
    room.apply(mv(4, 1));
    assert!(swims(of_pet(&ear)));
    tell(&mut room, owner, &ear, "Rex teleport");
    tick(&mut room);
    assert!(!swims(of_pet(&ear)), "it is with its owner");
}

#[test]
fn a_tile_that_counts_has_one_less_on_it_once_a_pet_is_taken_away() {
    let tile = furniture(THING, "colorplate", 5, "0", at(4, 1));
    let (mut room, _, owner, ear) = playground(pet(50, OWNER), Some(tile));
    let mv = |x, y| Command::MovePet(owner, REX, at(x, y), Direction::North);
    let count = |ear: &Ear| {
        let heard = of_pet(ear).into_iter();
        heard.filter(|h| h.starts_with("item")).collect::<Vec<_>>()
    };
    room.apply(mv(4, 1));
    assert_eq!(count(&ear), ["item 2 is 1"]);
    room.apply(mv(3, 1));
    assert_eq!(count(&ear), ["item 2 is 0"]);
    room.apply(mv(4, 1));
    let any = Licence {
        anywhere: true,
        without_limit: true,
    };
    room.apply(Command::TakePet(owner, REX, any));
    assert_eq!(count(&ear), ["item 2 is 1", "item 2 is 0"]);
}
