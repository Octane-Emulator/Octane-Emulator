//! Effects that come out of boxes.

use std::sync::Arc;

use polaris_game::furniture::Kind;
use polaris_server::sample;

use crate::memory::Tables;
use crate::world::{Client, World};

const NEW: u16 = 2867;
const WORN: u16 = 1959;
const GONE: u16 = 2703;
const WHISPER: u16 = 2704;

/// User 1 has a box with an effect in their room.
fn boxed(change: impl FnOnce(&mut Tables)) -> impl FnOnce(&mut Tables) {
    move |tables| {
        let mut room = sample::room(1);
        room.owner_id = 1;
        tables.rooms.insert(1, room);
        let mut article = sample::article(1);
        let definition = Arc::make_mut(&mut article.definition);
        definition.kind = Kind::named("fx_box");
        definition.service.effect_on_men = 44;
        definition.service.effect_on_women = 44;
        tables.catalogue = vec![article];
        let mut item = sample::stored(5, 1);
        (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
        tables.furniture.insert(5, item);
        change(tables);
    }
}

async fn open(client: &mut Client) {
    client.go_to(1).await;
    client
        .say(99, |body| {
            body.write_i32(5);
            body.write_i32(0);
        })
        .await;
}

#[tokio::test]
async fn whoever_opens_a_box_has_the_effect_and_wears_it() {
    let world = World::with(boxed(|_| {})).await;
    let mut one = world.log_in(1).await;
    open(&mut one).await;
    let new = one.until(NEW).await;
    let right = [44_i32, 0, i32::MAX].map(i32::to_be_bytes).concat();
    assert_eq!(new, [&right[..], &[1]].concat());
    let worn = one.until(WORN).await;
    assert_eq!(worn, [0, 0, 0, 44, 0, 0, 0, 0, 1]);
    one.until(GONE).await;
    world
        .keeps(|tables| tables.effects.clone(), vec![(1, 44)])
        .await;
    world.keeps(|tables| tables.furniture.len(), 0).await;
}

#[tokio::test]
async fn a_box_stays_shut_for_whoever_has_the_effect() {
    let world = World::with(boxed(|tables| tables.effects.push((1, 44)))).await;
    let mut one = world.log_in(1).await;
    open(&mut one).await;
    let told = one.until(WHISPER).await;
    let told = String::from_utf8_lossy(&told);
    assert!(told.contains("so the box stays closed"), "{told}");
    world.keeps(|tables| tables.furniture.len(), 1).await;
}
