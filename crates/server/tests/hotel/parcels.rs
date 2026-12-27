//! Boxes with a pet in them.

use std::sync::Arc;

use polaris_game::furniture::Parcel;
use polaris_game::room::pet::Species;
use polaris_protocol::PacketReader;
use polaris_server::sample;

use crate::memory::Tables;
use crate::world::{Client, World};

const NAMED: u16 = 546;
const ASKED: u16 = 2380;
const ALERT: u16 = 1404;
const PETS: u16 = 374;

/// User 1 has a box in their room, with an animal of kind 3 in it that lies in a basket.
fn box_of_one(knows: bool) -> impl FnOnce(&mut Tables) {
    move |tables| {
        let mut room = sample::room(1);
        room.owner_id = 1;
        tables.rooms.insert(1, room);
        let mut parcel = sample::article(1);
        Arc::make_mut(&mut parcel.definition).service.parcel = Parcel::of("box", "3 basket");
        let mut basket = sample::article(2);
        "basket".clone_into(&mut Arc::make_mut(&mut basket.definition).name);
        tables.catalogue = vec![parcel, basket];
        let mut item = sample::stored(5, 1);
        (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
        tables.furniture.insert(5, item);
        if knows {
            tables.species.push(Species {
                number: 3,
                ..Species::default()
            });
        }
    }
}

async fn name(client: &mut Client, name: &str) {
    client
        .say(3698, |body| {
            body.write_i32(5);
            body.write_string(name).unwrap();
        })
        .await;
}

/// What is said of the name.
async fn verdict(client: &mut Client) -> (i32, i32, String) {
    let told = client.until(NAMED).await;
    let mut body = PacketReader::new(&told);
    let [item, code] = std::array::from_fn(|_| body.read_i32().unwrap());
    (item, code, body.read_string().unwrap().into_owned())
}

#[tokio::test]
async fn a_pet_comes_out_of_its_box_with_a_name() {
    let world = World::with(box_of_one(true)).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(99, |body| {
        body.write_i32(5);
        body.write_i32(0);
    })
    .await;
    assert_eq!(one.until(ASKED).await, 5_i32.to_be_bytes());
    name(&mut one, "R!x").await;
    assert_eq!(verdict(&mut one).await, (5, 3, "!".to_owned()));

    name(&mut one, "Rex").await;
    let shown = one.until(PETS).await;
    assert!(shown.windows(3).any(|part| part == b"Rex"), "{shown:?}");
    // Its basket stands where the box did.
    let furniture = |tables: &Tables| {
        let all = tables.furniture.values();
        all.map(|i| (i.article, i.place.room, i.place.x, i.place.y))
            .collect::<Vec<_>>()
    };
    world.keeps(furniture, vec![(2, 1, 2, 1)]).await;
    world.keeps(|tables| tables.pets.len(), 1).await;
}

#[tokio::test]
async fn a_box_with_an_animal_nobody_knows_stays_shut() {
    let world = World::with(box_of_one(false)).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    name(&mut one, "Rex").await;
    one.until(ALERT).await;
    assert_eq!(verdict(&mut one).await, (5, 0, String::new()));
    world.keeps(|tables| tables.furniture.len(), 1).await;
    world.keeps(|tables| tables.pets.len(), 0).await;
}
