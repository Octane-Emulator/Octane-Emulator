//! What people do with horses.

use std::sync::Arc;

use octane_game::PetId;
use octane_game::room::pet::{Attire, Horse, Looks, Saddle};
use octane_protocol::PacketReader;
use octane_server::sample;

use crate::memory::Tables;
use crate::people::{grant, rooms, talk, told, with};
use crate::world::{Client, World};

const HAS: u16 = 994;
const LOOKS: u16 = 1924;
const REMOVED: u16 = 159;
const WEARS: u16 = 1167;
const RIDE: u16 = 1036;
const HORSE: i32 = 6;

const fn saddle(article: i32) -> Saddle {
    Saddle {
        article,
        part: 9,
        palette: 0,
        effect: 77,
    }
}

/// User 1 has a horse in their room 1, a saddle 5 with them, and a dye 6 in the room.
fn stable(tables: &mut Tables) {
    rooms(tables);
    let mut horse = sample::pet(HORSE, 1);
    horse.looks = Looks::Horse(Horse {
        mane: 1,
        mane_colour: 1,
        saddle: None,
        is_for_all: false,
    });
    tables.shelter(horse, 1, 1, 1);
    let attires = [
        ("horse_saddle1", Attire::Saddle(saddle(21))),
        ("horse_dye_2", Attire::Coat(2)),
    ];
    for ((number, item), (name, attire)) in [(21, 5), (22, 6)].into_iter().zip(attires) {
        let mut article = sample::article(number);
        let definition = Arc::make_mut(&mut article.definition);
        name.clone_into(&mut definition.name);
        definition.service.attire = Some(attire);
        tables.catalogue.push(article);
        let mut stored = sample::stored(item, 1);
        stored.article = number;
        if item == 6 {
            (stored.place.room, stored.place.x, stored.place.y) = (1, 2, 2);
        }
        tables.furniture.insert(item, stored);
    }
}

fn worn(tables: &Tables) -> (i32, Option<Saddle>, bool) {
    let pet = &tables.pets[&PetId::new(HORSE)].1.pet;
    let Looks::Horse(horse) = &pet.looks else {
        panic!("a horse is none");
    };
    (pet.breed, horse.saddle, horse.is_for_all)
}

fn owned(tables: &Tables) -> Vec<(i32, i32)> {
    let furniture = tables.furniture.values();
    furniture
        .map(|item| (item.article, item.place.room))
        .collect()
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
async fn a_horse_is_saddled_dyed_and_unsaddled() {
    let world = World::with(stable).await;
    let mut one = world.log_in(1).await;
    ask(&mut one, 3150, &[]).await;
    one.until(HAS).await;
    one.go_to(1).await;

    ask(&mut one, 1328, &[5, HORSE]).await;
    one.until(LOOKS).await;
    one.until(REMOVED).await;
    ask(&mut one, 1328, &[6, HORSE]).await;
    one.until(LOOKS).await;
    ask(&mut one, 1472, &[HORSE]).await;
    one.until(LOOKS).await;
    world.keeps(worn, (6, Some(saddle(21)), true)).await;
    world.keeps(owned, vec![]).await;

    ask(&mut one, 186, &[HORSE]).await;
    one.until(LOOKS).await;
    world.keeps(worn, (6, None, true)).await;
    world.keeps(owned, vec![(21, 0)]).await;
}

#[tokio::test]
async fn nobody_does_up_the_horse_of_another() {
    let world = World::with(stable).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    for (header, numbers) in [(1328, &[6, HORSE][..]), (186, &[HORSE]), (1472, &[HORSE])] {
        ask(&mut two, header, numbers).await;
    }
    let before = world.change(|tables| (worn(tables), owned(tables)));
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(world.change(|tables| (worn(tables), owned(tables))), before);
    assert_eq!(before.0, (sample::pet(HORSE, 1).breed, None, false));
}

#[tokio::test]
async fn somebody_rides_their_horse_and_gets_off() {
    let world = World::with(|tables| {
        stable(tables);
        with(tables, 1, |one| grant(one, "cmd_teleport"));
        let (_, lodging) = tables.pets.get_mut(&PetId::new(HORSE)).unwrap();
        if let Looks::Horse(horse) = &mut lodging.pet.looks {
            horse.saddle = Some(saddle(21));
        }
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut worn = Vec::new();
    for gets_on in [true, false] {
        one.say(RIDE, |body| {
            body.write_i32(HORSE);
            body.write_bool(gets_on);
        })
        .await;
        let packet = one.until(WEARS).await;
        let mut body = PacketReader::new(&packet);
        body.read_i32().unwrap();
        worn.push(body.read_i32().unwrap());
        if gets_on {
            // It does nothing up there, and is not for later either.
            talk(&mut one, ":teleport").await;
        }
    }
    talk(&mut one, ":teleport").await;
    told(&mut one, "Teleporting enabled!").await;
    assert_eq!(worn, [77, 0]);
}
