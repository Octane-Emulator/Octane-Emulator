//! Clothing that comes as furniture.

use std::sync::Arc;

use polaris_server::clothing::Cloth;
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::with;
use crate::world::{Client, World};

const WARDROBE: u16 = 1450;
const NOTICE: u16 = 1992;

/// User 1 has a coat in their room, and nobody has the hat.
fn coat(change: impl FnOnce(&mut Tables)) -> impl FnOnce(&mut Tables) {
    move |tables| {
        let mut room = sample::room(1);
        room.owner_id = 1;
        tables.rooms.insert(1, room);
        let mut article = sample::article(1);
        "clothing_Coat".clone_into(&mut Arc::make_mut(&mut article.definition).name);
        tables.catalogue = vec![article];
        let mut item = sample::stored(5, 1);
        (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
        tables.furniture.insert(5, item);
        let cloth = |id, name: &str, sets: &[i32]| Cloth {
            id,
            name: name.to_owned(),
            sets: sets.to_vec(),
        };
        tables.clothing = vec![
            cloth(3, "clothing_hat", &[70]),
            cloth(4, "clothing_coat", &[81, 82]),
        ];
        change(tables);
    }
}

async fn redeem(client: &mut Client) {
    client.go_to(1).await;
    client.say(3374, |body| body.write_i32(5)).await;
}

#[tokio::test]
async fn a_coat_goes_into_its_owners_wardrobe() {
    let world = World::with(coat(|_| {})).await;
    let mut one = world.log_in(1).await;
    redeem(&mut one).await;
    let wardrobe = one.until(WARDROBE).await;
    let sets = [2_i32, 81, 82, 1].map(i32::to_be_bytes).concat();
    let right = [&sets[..], b"\0\x0dclothing_coat"].concat();
    assert!(wardrobe.starts_with(&right), "{wardrobe:?}");
    let told = one.until(NOTICE).await;
    assert!(told.starts_with(b"\0\x1afigureset.redeemed.success"));
    world
        .keeps(|tables| tables.redeemed.clone(), vec![(1, 4)])
        .await;
    world.keeps(|tables| tables.furniture.len(), 0).await;
}

#[tokio::test]
async fn what_somebody_has_in_their_wardrobe_stays_furniture() {
    let has_it = |tables: &mut Tables| {
        with(tables, 1, |one| one.clothing.push(4));
    };
    let world = World::with(coat(has_it)).await;
    let mut one = world.log_in(1).await;
    redeem(&mut one).await;
    let told = one.until(NOTICE).await;
    assert!(told.starts_with(b"\0\x1afigureset.already.redeemed"));
    world.keeps(|tables| tables.furniture.len(), 1).await;
}
