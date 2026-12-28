//! Pets, and what the hotel knows of animals.

use std::collections::{BTreeMap, HashSet};

use polaris_game::furniture::Owner;
use polaris_game::room::pet::{
    Horse, Lodging, Looks, Moods, Needs, Saddle, Species, Teaching, Uses, Vocal,
};
use polaris_game::walking::Status;
use polaris_game::{Direction, Pet, PetId, Position};
use polaris_server::furniture::Remains;
use polaris_server::pet::{Fauna, Newborn, Unpacking, Whereabouts};
use polaris_server::sample;
use polaris_server::store::Store;

use crate::PEOPLE;
use crate::fixture::Fixture;

/// Pets of user 7: a dog, a horse and a plant in room 5, and a gnome and a plant in none; and one of
/// nobody. The horse has a saddle that says how it is drawn.
const PETS: &str = r"
INSERT INTO items_base (id, item_name, public_name, customparams, interaction_type)
    VALUES (90, 'horse_saddle_x', '', '15 4 12 3 77', 'default');
INSERT INTO rooms (id, owner_id, name) VALUES (5, 7, 'Stable'), (6, 7, 'Attic');
INSERT INTO users_pets (id, user_id, room_id, name, race, type, color, happiness, experience, energy,
        hunger, thirst, respect, created, x, y, z, rot, hair_style, hair_color, saddle, ride,
        gnome_data, saddle_item_id)
    VALUES (1, 7, 5, 'Rex', 3, 0, 'FFFFFF', 90, 120, 80, 10, 20, 4, 1000, 3, 4, 1.25, 6, -1, 0, '0',
            '0', '', NULL),
        (2, 7, 5, 'Bella', 1, 15, 'A05B2C', 100, 0, 100, 0, 0, 0, 0, -1, 4, 0, 2, 3, 61, '1', '1',
            '', 90),
        (3, 7, 5, 'Fern', 0, 16, 'FFFFFF', 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, -1, 0, '0', '0', '',
            NULL),
        (4, 7, 0, 'Gimli', 0, 26, 'FFFFFF', 100, 0, 100, 0, 0, 0, 0, 0, 0, 0, 0, -1, 0, '0', '0',
            '5 0 -1', NULL),
        (5, 7, 0, 'Weed', 0, 16, 'FFFFFF', 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, -1, 0, '0', '0', '',
            NULL),
        (6, 99, 5, 'Lost', 0, 0, 'FFFFFF', 0, 0, 0, 0, 0, 0, 0, 1, 1, 0, 0, -1, 0, '0', '0', '',
            NULL);
";

fn hotel_with_pets() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    hotel.run(PETS);
    Some(hotel)
}

fn rex() -> Lodging {
    Lodging {
        pet: Pet {
            id: PetId::new(1),
            name: "Rex".to_owned(),
            owner: Owner {
                id: 7,
                name: "Séb".into(),
            },
            species: Species::default().into(),
            breed: 3,
            colour: "FFFFFF".to_owned(),
            looks: Looks::Plain,
            needs: Needs {
                happiness: 90,
                energy: 80,
                hunger: 10,
                thirst: 20,
            },
            experience: 120,
            respect: 4,
            born: 1000,
        },
        position: Position::new(3, 4),
        height: 1.25,
        facing: Direction::West,
    }
}

#[test]
fn pets_are_found_where_they_are() {
    let Some(hotel) = hotel_with_pets() else {
        return;
    };
    let fauna = Fauna::from_iter([Species {
        number: 26,
        moods: Moods {
            happy: vec![Status::Sit],
            ..Moods::default()
        },
        ..Species::default()
    }]);

    let in_room = hotel.store.pets_in(5, &fauna).unwrap();
    assert_eq!(in_room.len(), 3, "but for nobody's");
    assert_eq!(in_room[0], rex());
    let horse = &in_room[1];
    assert_eq!(
        horse.pet.species.number, 15,
        "though nothing is known of it"
    );
    let saddled = Looks::Horse(Horse {
        mane: 3,
        mane_colour: 61,
        saddle: Some(Saddle {
            article: 90,
            part: 12,
            palette: 3,
            effect: 77,
        }),
        is_for_all: true,
    });
    assert_eq!(horse.pet.looks, saddled);
    let nowhere = Position::new(u16::MAX, u16::MAX);
    assert_eq!(horse.position, nowhere, "on no floor there is");

    assert!(in_room[2].pet.plant().is_some());

    let theirs = hotel.store.pets_of(7, &fauna).unwrap();
    assert_eq!(theirs.len(), 2);
    assert_eq!(theirs[0].looks, Looks::Gnome("5 0 -1".to_owned()));
    assert_eq!(theirs[0].species, fauna.species(26));
    assert_eq!(hotel.store.pets_of(8, &fauna).unwrap(), []);
}

#[test]
fn what_becomes_of_a_pet_is_written_down() {
    let Some(hotel) = hotel_with_pets() else {
        return;
    };
    let mut lodging = rex();
    lodging.pet.name = "Max".to_owned();
    lodging.pet.needs = Needs {
        happiness: 1,
        energy: 2,
        hunger: 3,
        thirst: 4,
    };
    lodging.pet.experience = 121;
    lodging.pet.respect = 5;
    lodging.position = Position::new(8, 9);
    lodging.height = 2.5;
    lodging.facing = Direction::South;
    hotel.store.put_pet(6, &lodging).unwrap();
    let fauna = Fauna::default();
    assert_eq!(hotel.store.pets_in(6, &fauna).unwrap(), [lodging.clone()]);

    lodging.pet.respect = 6;
    hotel.store.put_pet_away(&lodging.pet).unwrap();
    let theirs = hotel.store.pets_of(7, &fauna).unwrap();
    assert_eq!(theirs[0], lodging.pet);
    let place = "SELECT CONCAT_WS(' ', room_id, x, y, z, rot) FROM users_pets WHERE id = 1";
    assert_eq!(hotel.ask(place), "0 0 0 0 0");
}

#[test]
fn only_pets_in_no_room_are_done_away_with() {
    let Some(hotel) = hotel_with_pets() else {
        return;
    };
    let pets = [1, 4, 77].map(PetId::new);
    hotel.store.delete_pets(&pets).unwrap();
    let left = hotel.ask("SELECT GROUP_CONCAT(id ORDER BY id) FROM users_pets");
    assert_eq!(left, "1,2,3,5,6");
}

#[test]
fn people_find_their_pets_by_the_names_of_rooms() {
    let Some(hotel) = hotel_with_pets() else {
        return;
    };
    hotel.run("UPDATE users_pets SET room_id = 6 WHERE id = 2;\n");
    let found = hotel.store.pets_out(7).unwrap();
    let names: Vec<(&str, &str)> = found
        .iter()
        .map(|pet| (pet.room_name.as_str(), pet.name.as_str()))
        .collect();
    assert_eq!(
        names,
        [("Attic", "Bella"), ("Stable", "Fern"), ("Stable", "Rex")]
    );
    let bella = Whereabouts {
        pet: PetId::new(2),
        name: "Bella".to_owned(),
        species: 15,
        breed: 1,
        colour: "A05B2C".to_owned(),
        room: 6,
        room_name: "Attic".to_owned(),
    };
    assert_eq!(found[0], bella);
    assert_eq!(hotel.store.pets_out(8).unwrap(), []);
}

#[test]
fn what_is_known_of_animals_comes_from_all_over() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        r"
INSERT INTO pet_actions (pet_type, pet_name, happy_actions, tired_actions, random_actions, can_swim)
    VALUES (1, 'Cat', '', '', '', '0'), (0, 'Dog', 'jmp;wav', 'lay', 'sit;nonsense', '1');
INSERT INTO pet_commands_data VALUES (1, 'sit', 2, 5, 3, 4), (2, 'free', 1, 0, 0, 0);
INSERT INTO pet_commands VALUES (0, 1), (0, 2), (1, 2), (1, 9), (8, 1);
INSERT INTO pet_vocals (pet_id, type, message) VALUES (-1, 'TIRED', 'Yawn'), (0, 'TIRED', 'Woof..'), (8, 'TIRED', 'Moo');
INSERT INTO items_base (id, item_name, public_name, interaction_type)
    VALUES (10, 'a', '', 'nest'), (11, 'b', '', 'pet_food'), (12, 'c', '', 'pet_drink'),
        (13, 'd', '', 'pet_toy'), (14, 'e', '', 'pet_trampoline'), (15, 'f', '', 'default');
INSERT INTO pet_items (pet_id, item_id) VALUES (-1, 10), (0, 11), (0, 12), (0, 13), (1, 14), (0, 15), (0, 99), (8, 10);
",
    );
    let fauna = hotel.store.fauna().unwrap();
    let known = fauna.all();
    assert_eq!(known.len(), 2);

    let only = |items: &[i32]| Some(HashSet::from_iter(items.iter().copied()));
    let free = Teaching {
        number: 2,
        word: "free".to_owned(),
        level: 1,
        experience: 0,
        happiness: 0,
        energy: 0,
    };
    let sit = Teaching {
        number: 1,
        word: "sit".to_owned(),
        level: 2,
        experience: 5,
        happiness: 3,
        energy: 4,
    };
    let mut dog = Species::clone(&known[0]);
    dog.vocals.values_mut().for_each(|lines| lines.sort());
    let lines = vec!["Woof..".to_owned(), "Yawn".to_owned()];
    assert_eq!(
        dog,
        Species {
            number: 0,
            tricks: vec![free.clone(), sit],
            moods: Moods {
                happy: ["jmp", "wav"].map(|key| Status::named(key).unwrap()).into(),
                sad: vec![Status::Lay],
                any: vec![Status::Sit],
            },
            vocals: BTreeMap::from([(Vocal::Tired, lines)]),
            uses: Uses {
                nests: only(&[10]),
                food: only(&[11]),
                drinks: only(&[12]),
                toys: only(&[13]),
            },
            swims: true,
            name: "Dog".to_owned(),
            young: None,
        }
    );
    let cat = &known[1];
    assert_eq!(cat.number, 1);
    assert!(!cat.swims);
    assert_eq!(cat.tricks, [free]);
    assert_eq!(cat.uses.food, None, "it eats anything");
    assert_eq!(cat.uses.toys, only(&[14]));
}

/// What the tests of the hotel use is something the database can hold.
#[test]
fn a_pet_to_test_with_is_one() {
    let Some(hotel) = hotel_with_pets() else {
        return;
    };
    let mut pet = sample::pet(1, 7);
    hotel.store.put_pet_away(&pet).unwrap();
    // Whose it is and what it looks like is not for a room to change.
    let kept = rex().pet;
    pet.owner = kept.owner;
    pet.breed = kept.breed;
    pet.born = kept.born;
    let fauna = Fauna::default();
    assert_eq!(hotel.store.pets_of(7, &fauna).unwrap()[0], pet);
}

#[test]
fn a_pet_comes_out_of_a_box_only_when_there_is_one() {
    let Some(hotel) = hotel_with_pets() else {
        return;
    };
    hotel.run(
        "INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES (700, 7, 5, 90, ''), (701, 7, 5, 90, '');\n",
    );
    let unpacking = |item, owner| Unpacking {
        item,
        owner,
        name: "Bo".to_owned(),
        pet: Newborn {
            species: 26,
            breed: 0,
            colour: "FFFFFF".to_owned(),
            looks: Some("5 0 -1 0".to_owned()),
        },
        nest: (item == 700).then_some(90),
        now: 1_000,
    };
    let fauna = Fauna::default();
    let unpack = |item, owner| hotel.store.unpack(&unpacking(item, owner), &fauna).unwrap();
    assert!(unpack(700, 8).is_none(), "not theirs");
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM users_pets"), "6");

    let (pet, nest) = unpack(700, 7).unwrap();
    assert_eq!((&*pet.name, pet.owner.id, pet.born), ("Bo", 7, 1_000));
    assert_eq!(pet.looks, Looks::Gnome("5 0 -1 0".to_owned()));
    let nest = nest.unwrap();
    assert_eq!((nest.article, nest.owner, nest.place.room), (90, 7, 0));
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM items WHERE id = 700"), "0");
    assert!(unpack(700, 7).is_none(), "it is gone");

    let (_, nest) = unpack(701, 7).unwrap();
    assert_eq!(nest, None);
    assert_eq!(hotel.ask("SELECT COUNT(*) FROM items"), "1");
}

#[test]
fn how_a_horse_looks_is_written_down() {
    let Some(hotel) = hotel_with_pets() else {
        return;
    };
    let bella = || {
        let pets = hotel.store.pets_in(5, &Fauna::default()).unwrap();
        pets.into_iter()
            .find(|lodging| lodging.pet.id == PetId::new(2))
            .unwrap()
    };
    let mut lodging = bella();
    let Looks::Horse(horse) = &mut lodging.pet.looks else {
        panic!("a horse is none");
    };
    assert_eq!(horse.saddle.unwrap().article, 90);
    (horse.mane, horse.mane_colour, horse.is_for_all) = (101, 50, false);
    lodging.pet.breed = 7;
    hotel.store.put_pet(5, &lodging).unwrap();
    assert_eq!(bella().pet, lodging.pet);

    if let Looks::Horse(horse) = &mut lodging.pet.looks {
        horse.saddle = None;
    }
    hotel.store.put_pet(5, &lodging).unwrap();
    assert_eq!(bella().pet, lodging.pet);
    let last = "SELECT CONCAT_WS(' ', saddle, saddle_item_id) FROM users_pets WHERE id = 2";
    assert_eq!(hotel.ask(last), "0 90", "which one it was stays known");
}

#[test]
fn a_saddle_comes_back_to_whose_horse_it_is() {
    let Some(hotel) = hotel_with_pets() else {
        return;
    };
    let saddle = Remains {
        item: 0,
        is_gone: false,
        finder: 7,
        prize: Some(90),
        state: String::new(),
    };
    let given = hotel.store.empty_broken(&saddle).unwrap().unwrap();
    assert_eq!((given[0].owner, given[0].article), (7, 90));
}
