//! Boxes that two people open together, and trophies that somebody writes on.

use std::sync::Arc;

use polaris_game::furniture::{Cracks, Kind};
use polaris_server::sample;
use polaris_server::shop::{Assortment, StoredOffer, StoredPage};

use crate::memory::Tables;
use crate::world::{Client, World};

const WAITS: u16 = 3201;
const PRIZE: u16 = 3712;
const WHISPER: u16 = 2704;

/// User 1 has a box in their room, and user 2 a key.
fn boxed(tables: &mut Tables) {
    let mut room = sample::room(1);
    room.owner_id = 1;
    tables.rooms.insert(1, room);
    let mut casket = sample::article(1);
    let mut key = sample::article(2);
    for (article, kind) in [(&mut casket, "mystery_box"), (&mut key, "mystery_key")] {
        let definition = Arc::make_mut(&mut article.definition);
        definition.kind = Kind::named(kind);
        definition.name = format!("{kind}_red");
    }
    tables.catalogue = vec![casket, key, sample::article(3)];
    for (id, owner) in [(5, 1), (6, 2)] {
        let mut item = sample::stored(id, owner);
        item.article = id - 4;
        (item.place.room, item.place.x, item.place.y) = (1, 2, id - 5);
        tables.furniture.insert(id, item);
    }
    tables.assortment = Assortment {
        pages: vec![StoredPage {
            id: 1,
            parent: -1,
            layout: "default_3x3".to_owned(),
            is_enabled: true,
            ..StoredPage::default()
        }],
        offers: vec![StoredOffer {
            id: 9,
            contents: "3".to_owned(),
            page: 1,
            amount: 1,
            ..StoredOffer::default()
        }],
        ..Assortment::default()
    };
}

async fn click(client: &mut Client, item: i32) {
    client
        .say(99, |body| {
            body.write_i32(item);
            body.write_i32(0);
        })
        .await;
}

async fn open(world: &World) -> (Client, Client) {
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut other = world.log_in(2).await;
    other.go_to(1).await;
    click(&mut one, 5).await;
    one.until(WAITS).await;
    other.until(WAITS).await;
    click(&mut other, 6).await;
    (one, other)
}

/// Whose there is what.
fn all(tables: &Tables) -> Vec<(i32, i32)> {
    let items = tables.furniture.values();
    let mut all: Vec<_> = items.map(|item| (item.owner, item.article)).collect();
    all.sort_unstable();
    all
}

#[tokio::test]
async fn both_have_something_of_a_box_that_they_open_together() {
    let world = World::with(|tables| {
        boxed(tables);
        tables.mysteries.push(("red".to_owned(), 9, 1));
    })
    .await;
    let (mut one, mut other) = open(&world).await;
    for client in [&mut one, &mut other] {
        let prize = client.until(PRIZE).await;
        assert_eq!(prize, [&[0, 1, b's'][..], &1003_i32.to_be_bytes()].concat());
    }
    world.keeps(all, vec![(1, 3), (2, 3)]).await;
}

#[tokio::test]
async fn nothing_is_used_up_while_nothing_can_be_in_a_box() {
    let world = World::with(|tables| {
        boxed(tables);
        tables.mysteries.push(("blue".to_owned(), 9, 1));
    })
    .await;
    let (mut one, mut other) = open(&world).await;
    for client in [&mut one, &mut other] {
        let told = client.until(WHISPER).await;
        let told = String::from_utf8_lossy(&told);
        assert!(told.contains("no prizes yet"), "{told}");
    }
    world.keeps(all, vec![(1, 1), (2, 2)]).await;
}

/// User 1 has a trophy that is still wrapped.
fn wrapped(tables: &mut Tables) {
    boxed(tables);
    let mut trophy = sample::article(3);
    trophy.make = polaris_server::furniture::Make::Engraved;
    let mut wrapping = sample::article(1);
    let definition = Arc::make_mut(&mut wrapping.definition);
    definition.kind = Kind::named("crackable");
    "mysterytrophy".clone_into(&mut definition.name);
    definition.service.cracks = Some(Cracks {
        blows: 9,
        prizes: vec![(3, 1)],
        ..Cracks::default()
    });
    tables.catalogue = vec![wrapping, sample::article(2), trophy];
    tables.furniture.remove(&6);
}

#[tokio::test]
async fn a_wrapped_trophy_has_on_it_what_its_owner_writes() {
    let world = World::with(wrapped).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(3074, |body| {
        body.write_i32(5);
        body.write_string("For\tthe best").unwrap();
    })
    .await;
    one.until(1534).await;
    let engraved = |tables: &Tables| {
        let item = tables.furniture.values().next().unwrap();
        let mut parts = item.state.split('\t');
        (
            parts.next().map(str::to_owned),
            parts.nth(1).map(str::to_owned),
        )
    };
    let name = sample::account(1).name;
    let right = (Some(name), Some("Forthe best".to_owned()));
    world.keeps(engraved, right).await;
}
