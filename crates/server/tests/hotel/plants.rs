//! Plants in rooms.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use polaris_game::furniture::Kind;
use polaris_game::{ItemId, Plant};
use polaris_protocol::PacketReader;
use polaris_server::sample;

use crate::memory::Tables;
use crate::world::World;

const FURNITURE: u16 = 1778;

/// Room 1 of user 1 has a plant 5 that nobody has watered for ages, and one of which nothing is known.
fn garden(tables: &mut Tables) {
    let mut room = sample::room(1);
    room.owner_id = 1;
    tables.rooms.insert(1, room);
    let mut plant = sample::article(1);
    let definition = Arc::make_mut(&mut plant.definition);
    definition.kind = Kind::named("plants");
    definition.service.grows = Some((3, 9));
    tables.catalogue = vec![plant];
    for id in [5, 6] {
        let mut item = sample::stored(id, 1);
        (item.place.room, item.place.x, item.place.y) = (1, id - 3, 1);
        tables.furniture.insert(id, item);
    }
    let old = Plant {
        grown: 2,
        watered_at: 1000,
        is_dead: false,
    };
    tables.plants.insert(ItemId::new(5), old);
}

#[tokio::test]
async fn plants_are_as_far_as_they_were_and_die_of_thirst() {
    let world = World::with(garden).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let of = |id: i32| {
        move |tables: &Tables| {
            let plant = tables.plants.get(&ItemId::new(id));
            plant.map(|plant| (plant.grown, plant.is_dead))
        }
    };
    world.keeps(of(5), Some((2, true))).await;
    world.keeps(of(6), Some((0, false))).await;
    world
        .keeps(|tables| tables.furniture[&5].state.clone(), "9".to_owned())
        .await;
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let watered = world.change(|tables| tables.plants[&ItemId::new(6)].watered_at);
    assert!(i64::try_from(since.as_secs()).unwrap() - watered < 60);

    for id in [5, 6] {
        one.say(3456, |body| {
            body.write_i32(2);
            body.write_i32(id);
        })
        .await;
        world.keeps(of(id), None).await;
        // Nobody takes things away faster.
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    // Nothing is left of the dead one.
    let left = |tables: &Tables| tables.furniture.keys().copied().collect::<Vec<_>>();
    world.keeps(left, vec![6]).await;
}

#[tokio::test]
async fn whoever_comes_in_is_told_how_long_a_plant_has() {
    let world = World::with(|tables| {
        garden(tables);
        tables.furniture.remove(&5);
        tables.plants.clear();
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let body = one.until(FURNITURE).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 1);
    body.read_i32().unwrap();
    body.read_string().unwrap();
    assert_eq!(body.read_i32().unwrap(), 1);
    for _ in 0..5 {
        body.read_i32().unwrap();
    }
    for _ in 0..2 {
        body.read_string().unwrap();
    }
    body.read_i32().unwrap();
    assert_eq!(body.read_i32().unwrap(), 7);
    assert_eq!(body.read_string().unwrap(), "0");
    let [thirsty, dies] = [(); 2].map(|()| body.read_i32().unwrap());
    assert!((1700..=1800).contains(&thirsty), "{thirsty}");
    assert!((86_300..=86_400).contains(&dies), "{dies}");
}
