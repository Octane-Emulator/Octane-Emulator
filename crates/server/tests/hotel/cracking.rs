//! Breaking things, and having what was in them.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::{Cracks, Kind, Membership};
use polaris_server::sample;

use crate::memory::Tables;
use crate::world::World;

const ADDED: u16 = 1534;
const OUT_OF_DATE: u16 = 3151;

/// User 1 has something in their room, two squares from the door, that breaks after two blows.
fn boxed(kind: &str, change: impl FnOnce(&mut Cracks)) -> impl FnOnce(&mut Tables) {
    let mut cracks = Cracks {
        blows: 2,
        prizes: vec![(2, 100)],
        ..Cracks::default()
    };
    change(&mut cracks);
    let kind = Kind::named(kind);
    move |tables| {
        let mut room = sample::room(1);
        room.owner_id = 1;
        tables.rooms.insert(1, room);
        let mut article = sample::article(1);
        let definition = Arc::make_mut(&mut article.definition);
        definition.kind = kind;
        definition.service.cracks = Some(cracks);
        tables.catalogue = vec![article, sample::article(2)];
        let mut item = sample::stored(5, 1);
        (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
        "1".clone_into(&mut item.state);
        tables.furniture.insert(5, item);
    }
}

/// Lets user 1 strike it once, who is beside it.
async fn strike(world: &World) -> crate::world::Client {
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.walk(1, 1).await;
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    one.say(99, |body| {
        body.write_i32(5);
        body.write_i32(0);
    })
    .await;
    one
}

/// What there is: its number, what it is, whose and in which room.
fn all(tables: &Tables) -> Vec<(i32, i32, i32, i32)> {
    let items = tables.furniture.values();
    let mut all: Vec<_> = items
        .map(|item| (item.id, item.article, item.owner, item.place.room))
        .collect();
    all.sort_unstable();
    all
}

#[tokio::test]
async fn what_was_in_an_egg_stands_in_the_room() {
    let world = World::with(boxed("crackable", |_| {})).await;
    let mut one = strike(&world).await;
    one.until(ADDED).await;
    world.keeps(all, vec![(6, 2, 1, 1)]).await;
}

#[tokio::test]
async fn what_was_in_a_master_goes_to_whoever_broke_it() {
    let world = World::with(boxed("crackable_master", |_| {})).await;
    let mut one = strike(&world).await;
    one.until(OUT_OF_DATE).await;
    world.keeps(all, vec![(5, 1, 1, 1), (6, 2, 1, 0)]).await;
}

#[tokio::test]
async fn a_box_can_let_somebody_into_the_club() {
    let club = |cracks: &mut Cracks| {
        cracks.prizes.clear();
        cracks.membership = Some((Membership::Club, 31));
    };
    let world = World::with(boxed("crackable_subscription_box", club)).await;
    let mut one = strike(&world).await;
    // What they may do now that they are in it.
    one.until(411).await;
    world.keeps(all, vec![]).await;
}
