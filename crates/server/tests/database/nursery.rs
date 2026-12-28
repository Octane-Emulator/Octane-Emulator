//! Pets that come and go, over a real database.

use polaris_game::furniture::ItemId;
use polaris_game::room::pet::{Litter, Lodging, Looks, MonsterPlant, Young};
use polaris_game::{Direction, Licence, PetId, Position, VisitId};
use polaris_server::pet::Fauna;
use polaris_server::pet::records::{Farewell, NurseryRecords, Planting, Yield};
use polaris_server::purse::{Booking, Currency};
use polaris_server::store::Store;

use crate::PEOPLE;
use crate::fixture::Fixture;

const NURSERY: &str = r"
INSERT INTO items_base (id, item_name, public_name, interaction_type) VALUES (90, 'mnstr_seed', '', 'monsterplant_seed');
INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES (700, 7, 5, 90, '3'), (701, 7, 5, 90, '1');
INSERT INTO rooms (id, owner_id, name) VALUES (5, 7, 'Garden');
INSERT INTO users_pets (id, user_id, room_id, name, race, type, color, created) VALUES (1, 7, 0, 'Rex', 3, 0, 'FFFFFF', 0), (2, 7, 5, 'Max', 3, 0, 'FFFFFF', 0);
";

fn nursery() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    hotel.run(NURSERY);
    Some(hotel)
}

fn planting() -> Planting {
    Planting {
        seed: 700,
        owner: 7,
        plant: MonsterPlant {
            body: 2,
            hue: 4,
            nose: [3, 4],
            eyes: [5, 6],
            mouth: [7, 8],
            dies_at: 260_200,
            may_breed: true,
            is_public: false,
            has_died: false,
            stage: 0,
        },
        now: 1_000,
    }
}

#[test]
fn a_plant_grows_from_a_seed_and_is_kept_as_it_is() {
    let Some(hotel) = nursery() else { return };
    let fauna = Fauna::default();
    let plant = hotel.store.plant_seed(&planting(), &fauna).unwrap();
    let mut plant = plant.unwrap();
    assert_eq!(
        (plant.name.as_str(), plant.born),
        ("Cyaneus Wailzor", 1_000)
    );
    assert_eq!(plant.looks, Looks::Plant(planting().plant));
    assert!(
        hotel
            .store
            .plant_seed(&planting(), &fauna)
            .unwrap()
            .is_none()
    );

    if let Looks::Plant(looks) = &mut plant.looks {
        (
            looks.dies_at,
            looks.may_breed,
            looks.is_public,
            looks.has_died,
        ) = (99, false, true, true);
    }
    plant.born = 500;
    let lodging = Lodging {
        pet: plant,
        position: Position::new(3, 4),
        height: 0.5,
        facing: Direction::South,
    };
    hotel.store.put_pet(5, &lodging).unwrap();
    let known = hotel.store.pets_in(5, &fauna).unwrap();
    assert_eq!(known.last(), Some(&lodging));
    assert_eq!(
        hotel.ask("SELECT MAX(name) FROM users_pets WHERE type = 16"),
        ""
    );

    let compost = hotel.store.compost(5, &lodging, Some(90)).unwrap().unwrap();
    assert_eq!(
        (compost.place.room, compost.place.x, compost.place.y),
        (5, 3, 4)
    );
    assert_eq!(compost.place.rotation, 4);
    assert_eq!(
        hotel.ask("SELECT COUNT(*) FROM users_pets WHERE type = 16"),
        "0"
    );
    assert_eq!(hotel.store.compost(5, &lodging, Some(90)).unwrap(), None);
}

#[test]
fn everybody_gets_their_seeds() {
    let Some(hotel) = nursery() else { return };
    let of = |user, state: &str| Yield {
        user,
        article: 90,
        state: state.to_owned(),
    };
    let seeds = hotel.store.harvest(&[of(7, "5"), of(8, "9")]).unwrap();
    let seeds: Vec<_> = seeds
        .iter()
        .map(|seed| {
            (
                seed.owner,
                seed.article,
                seed.place.room,
                seed.state.as_str(),
            )
        })
        .collect();
    assert_eq!(seeds, [(7, 90, 0, "5"), (8, 90, 0, "9")]);
}

#[test]
fn a_young_one_comes_out_of_a_nest_once() {
    let Some(hotel) = nursery() else { return };
    let litter = Litter {
        visit: VisitId::new(1),
        user: 7,
        nest: ItemId::new(701),
        kind: "pet_breeding_dog".to_owned(),
        name: "Bo".to_owned(),
        species: 29,
        breed: 12,
        rarity: 2,
        licence: Licence::default(),
    };
    let fauna = Fauna::default();
    let young = hotel.store.deliver(&litter, &fauna, 900).unwrap().unwrap();
    assert_eq!(
        (
            young.name.as_str(),
            young.species.number,
            young.breed,
            young.born
        ),
        ("Bo", 29, 12, 900)
    );
    assert_eq!(hotel.store.deliver(&litter, &fauna, 900).unwrap(), None);
}

#[test]
fn only_a_pet_that_is_paid_for_retires() {
    let Some(hotel) = nursery() else { return };
    hotel.run("UPDATE users SET credits = 30 WHERE id = 7;\n");
    let price = |credits: i32| Booking::grant(7, Currency::CREDITS, -credits, "pets.retirement");
    let retire =
        |pet, price: Option<&Booking>| hotel.store.retire(7, PetId::new(pet), price).unwrap();
    assert_eq!(retire(1, Some(&price(31))), Farewell::TooDear);
    assert_eq!(
        retire(2, Some(&price(5))),
        Farewell::Unknown,
        "it is in a room"
    );
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 7"), "30");
    assert!(matches!(
        retire(1, Some(&price(25))),
        Farewell::Gone(Some(_))
    ));
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 7"), "5");
    assert_eq!(retire(1, None), Farewell::Unknown);
}

#[test]
fn it_is_known_what_two_animals_can_have() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(
        r"
DELETE FROM pet_actions;
DELETE FROM pet_breeding_races;
INSERT INTO pet_actions (pet_type, pet_name, offspring_type, happy_actions, tired_actions, random_actions)
    VALUES (0, 'Dog', 29, '', '', ''), (2, 'Croc', -1, '', '', '');
INSERT INTO pet_breeding_races (pet_type, rarity_level, breed) VALUES (29, 2, 9), (29, 1, 3), (28, 1, 1);
",
    );
    let fauna = hotel.store.fauna().unwrap();
    let dogs = Young {
        species: 29,
        breeds: vec![(1, 3), (2, 9)],
    };
    assert_eq!(fauna.species(0).name, "Dog");
    assert_eq!(fauna.species(0).young, Some(dogs));
    assert_eq!(fauna.species(2).young, None);
}
