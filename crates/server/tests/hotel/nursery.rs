//! Pets that come and go: plants from seeds, seeds from plants, and pets that retire.

use std::sync::Arc;
use std::time::Duration;

use octane_game::furniture::Kind;
use octane_game::room::pet::{LIVES_FOR, Looks, MonsterPlant, Species};
use octane_game::{Pet, PetId};
use octane_protocol::PacketReader;
use octane_server::purse::{Currency, Purse};
use octane_server::{House, sample};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const ROOM_PETS: u16 = 374;
const SEEDS: u16 = 1553;
const PLACED: u16 = 1534;
const REMOVED: u16 = 3253;
const PRICE: u16 = 10309;
const PETS: u16 = 3522;
const RETIRED: u16 = 10311;

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(since.unwrap().as_secs()).unwrap()
}

fn grown(id: i32) -> Pet {
    Pet {
        looks: Looks::Plant(MonsterPlant {
            body: 6,
            hue: 1,
            nose: [1, 1],
            eyes: [1, 1],
            mouth: [1, 1],
            dies_at: now() + LIVES_FOR,
            may_breed: true,
            is_public: false,
            has_died: false,
            stage: 0,
        }),
        species: Species {
            number: 16,
            ..Species::default()
        }
        .into(),
        born: now() - 5_000,
        ..sample::pet(id, 1)
    }
}

/// Room 1 of user 1 has a seed 5 in it, and plants 41 and 42. The hotel has seeds and compost.
fn garden(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = [
        "mnstr_seed",
        "mnstr_seed_rare",
        "mnstr_compost",
        "pet_breeding_dog",
    ]
    .iter()
    .zip(1..)
    .map(|(name, id)| {
        let mut article = sample::article(id);
        let definition = Arc::make_mut(&mut article.definition);
        (*name).clone_into(&mut definition.name);
        if id < 3 {
            definition.kind = Kind::named("monsterplant_seed");
        }
        article
    })
    .collect();
    let mut seed = sample::stored(5, 1);
    (seed.place.room, seed.place.x, seed.place.y) = (1, 2, 1);
    "3".clone_into(&mut seed.state);
    tables.furniture.insert(5, seed);
    tables.shelter(grown(41), 1, 3, 1);
    tables.shelter(grown(42), 1, 3, 2);
}

async fn ask(client: &mut Client, header: u16, numbers: &[i32]) {
    client
        .say(header, |body| {
            for &number in numbers {
                body.write_i32(number);
            }
        })
        .await;
}

#[tokio::test]
async fn a_seed_becomes_a_plant() {
    let world = World::with(garden).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    ask(&mut one, 99, &[5, 0]).await;
    let shown = one.until(ROOM_PETS).await;
    let mut body = PacketReader::new(&shown);
    assert_eq!(body.read_i32().unwrap(), 1);
    let plant = PetId::new(body.read_i32().unwrap());
    let is_there = move |tables: &Tables| {
        let (room, lodging) = &tables.pets[&plant];
        (*room, lodging.position.x, lodging.pet.plant().is_some())
    };
    world.keeps(is_there, (1, 2, true)).await;
    world
        .keeps(|tables| tables.furniture.contains_key(&5), false)
        .await;
}

#[tokio::test]
async fn a_plant_goes_by_its_looks_whatever_it_is_called() {
    let world = World::with(|tables| {
        garden(tables);
        tables.shelter(grown(43), 0, 0, 0);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut called = async |new: Option<&str>| {
        if let Some(new) = new {
            one.say(10300, |body| {
                body.write_i32(43);
                body.write_string(new).unwrap();
            })
            .await;
        }
        ask(&mut one, 3095, &[]).await;
        let shown = one.until(PETS).await;
        let mut body = PacketReader::new(&shown);
        let numbers: [i32; 4] = std::array::from_fn(|_| body.read_i32().unwrap());
        assert_eq!(numbers, [1, 1, 1, 43]);
        body.read_string().unwrap().into_owned()
    };
    let before = called(None).await;
    assert_eq!(called(Some("Rosie")).await, before);
}

#[tokio::test]
async fn two_plants_of_one_leave_a_seed() {
    let world = World::with(garden).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // They are seen to be grown at the first cycle.
    tokio::time::sleep(Duration::from_millis(700)).await;
    ask(&mut one, 1638, &[0, 41, 42]).await;
    let told = one.until(SEEDS).await;
    let mut body = PacketReader::new(&told);
    let item = body.read_i32().unwrap();
    // A shroomer is as rare as three, and grey adds one.
    let seed = move |tables: &Tables| {
        let seed = tables.furniture.get(&item)?;
        Some((
            seed.article,
            seed.owner,
            seed.place.room,
            seed.state.clone(),
        ))
    };
    world.keeps(seed, Some((1, 1, 0, "5".to_owned()))).await;
    let may_breed = |tables: &Tables| {
        let plants = [41, 42].map(|id| tables.pets[&PetId::new(id)].1.pet.plant().copied());
        plants.map(|plant| plant.unwrap().may_breed)
    };
    world.keeps(may_breed, [false; 2]).await;
}

#[tokio::test]
async fn a_dead_plant_leaves_compost_where_it_stood() {
    let world = World::with(|tables| {
        garden(tables);
        let mut dead = grown(43);
        if let Looks::Plant(plant) = &mut dead.looks {
            plant.dies_at = 1_000;
        }
        tables.shelter(dead, 1, 2, 2);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    ask(&mut one, 3835, &[43]).await;
    one.until(PLACED).await;
    let compost = |tables: &Tables| {
        let all = tables.furniture.values().filter(|item| item.article == 3);
        all.map(|item| (item.place.room, item.place.x, item.place.y))
            .collect::<Vec<_>>()
    };
    world.keeps(compost, vec![(1, 2, 2)]).await;
    world
        .keeps(|tables| tables.pets.contains_key(&PetId::new(43)), false)
        .await;
}

fn with_retirement(price: Option<i32>) -> House {
    let mut house = World::house();
    house.pets.retirement = price;
    house
}

#[tokio::test]
async fn a_pet_retires_for_what_that_costs() {
    let world = World::open(with_retirement(Some(25)), |tables| {
        rooms(tables);
        tables.money.insert((1, -1), 30);
        for id in [51, 52] {
            tables.shelter(sample::pet(id, 1), 0, 0, 0);
        }
        with(tables, 1, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 30)]);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    // What pets they have is looked up after they are in.
    ask(&mut one, 3095, &[]).await;
    one.until(PETS).await;
    ask(&mut one, 10308, &[]).await;
    assert_eq!(number(&one.until(PRICE).await), 25);
    let verdict = |told: &[u8]| {
        let mut body = PacketReader::new(told);
        [(); 2].map(|()| body.read_i32().unwrap())
    };
    ask(&mut one, 10310, &[51]).await;
    assert_eq!(number(&one.until(REMOVED).await), 51);
    assert_eq!(verdict(&one.until(RETIRED).await), [51, 0]);
    for (pet, why) in [(51, 2), (52, 3)] {
        tokio::time::sleep(Duration::from_millis(1_050)).await;
        ask(&mut one, 10310, &[pet]).await;
        assert_eq!(verdict(&one.until(RETIRED).await), [pet, why]);
    }
    let left = |tables: &Tables| tables.pets.keys().map(|id| id.get()).collect::<Vec<_>>();
    world.keeps(left, vec![52]).await;
}

#[tokio::test]
async fn no_pet_retires_in_a_hotel_that_does_not_offer_it() {
    let world = World::open(with_retirement(None), |tables| {
        tables.shelter(sample::pet(51, 1), 0, 0, 0);
    })
    .await;
    let mut one = world.log_in(1).await;
    ask(&mut one, 10308, &[]).await;
    assert_eq!(number(&one.until(PRICE).await), -1);
    ask(&mut one, 10310, &[51]).await;
    let told = one.until(RETIRED).await;
    assert_eq!(told[4..], 1_i32.to_be_bytes());
}
