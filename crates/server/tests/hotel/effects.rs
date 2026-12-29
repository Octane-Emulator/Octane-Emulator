//! Effects that come out of boxes, and ways out that one walks onto.

use std::sync::Arc;
use std::time::Duration;

use octane_game::furniture::Kind;
use octane_server::effect::Owned;
use octane_server::sample;

use crate::memory::Tables;
use crate::people::{rooms, with};
use crate::world::{Client, World};

const FOLLOW: u16 = 2023;
const NEW: u16 = 2867;
const WORN: u16 = 1959;
const GONE: u16 = 2703;
const WHISPER: u16 = 2704;
const ALL: u16 = 340;
const WEARS: u16 = 3473;
const OVER: u16 = 2228;
const SEEN: u16 = 1167;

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
async fn whoever_opens_a_box_wears_the_effect_and_does_not_have_it() {
    let world = World::with(boxed(|_| {})).await;
    let mut one = world.log_in(1).await;
    open(&mut one).await;
    let seen = one.until(SEEN).await;
    assert_eq!(numbers(&seen)[1], 44);
    one.until(GONE).await;
    world.keeps(|tables| tables.furniture.len(), 0).await;
    world.keeps(|tables| tables.effects.len(), 0).await;
}

#[tokio::test]
async fn a_box_stays_shut_for_whoever_has_the_effect() {
    let has = |tables: &mut Tables| {
        with(tables, 1, |account| {
            account.effects = vec![owned(44, 0, -1, 1)];
        });
    };
    let world = World::with(boxed(has)).await;
    let mut one = world.log_in(1).await;
    open(&mut one).await;
    let told = one.until(WHISPER).await;
    let told = String::from_utf8_lossy(&told);
    assert!(told.contains("so the box stays closed"), "{told}");
    world.keeps(|tables| tables.furniture.len(), 1).await;
}

/// User 1 has a whole totem in their room, with an effect for them.
fn totem(tables: &mut Tables) {
    let mut room = sample::room(1);
    room.owner_id = 1;
    tables.rooms.insert(1, room);
    let pieces = [
        (6, "totem_leg", "9"),
        (7, "totem_head", "12"),
        (5, "totem_planet", "1"),
    ];
    for ((id, kind, state), z) in pieces.into_iter().zip([0.0, 1.0, 2.0]) {
        let mut article = sample::article(id);
        let definition = Arc::make_mut(&mut article.definition);
        definition.id = id;
        definition.kind = Kind::named(kind);
        tables.catalogue.push(article);
        let mut item = sample::stored(id, 1);
        item.article = id;
        state.clone_into(&mut item.state);
        (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
        item.place.z = z;
        tables.furniture.insert(id, item);
    }
}

#[tokio::test]
async fn whoever_has_a_totem_has_its_effect_and_wears_it() {
    let world = World::with(totem).await;
    let mut one = world.log_in(1).await;
    open(&mut one).await;
    let new = one.until(NEW).await;
    assert_eq!(numbers(&new[..8]), [25, 0]);
    let worn = one.until(WORN).await;
    assert_eq!(numbers(&worn[..8]), [25, 86_400]);
    world
        .keeps(|tables| tables.effects.clone(), vec![(1, 25)])
        .await;
}

/// User 1 has a way out in their room, right in front of the door, which leads to room 2.
fn way_out(change: impl FnOnce(&mut Tables)) -> impl FnOnce(&mut Tables) {
    move |tables| {
        for id in [1, 2] {
            let mut room = sample::room(id);
            room.owner_id = 2;
            tables.rooms.insert(id, room);
        }
        let mut article = sample::article(1);
        Arc::make_mut(&mut article.definition).kind = Kind::named("step_link");
        Arc::make_mut(&mut article.definition).allows_walking = true;
        tables.catalogue = vec![article];
        let mut item = sample::stored(5, 1);
        (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
        "internalLink=2;".clone_into(&mut item.state);
        tables.furniture.insert(5, item);
        change(tables);
    }
}

async fn walk_out(client: &mut Client) {
    client.go_to(1).await;
    client
        .say(3320, |body| {
            body.write_i32(2);
            body.write_i32(1);
        })
        .await;
}

#[tokio::test]
async fn whoever_walks_onto_a_way_out_is_shown_the_room_it_leads_to() {
    let world = World::with(way_out(|_| {})).await;
    let mut one = world.log_in(1).await;
    walk_out(&mut one).await;
    let link = one.until(FOLLOW).await;
    assert_eq!(&link[2..], b"navigator/goto/2");
}

/// What a client is told in numbers.
fn numbers(packet: &[u8]) -> Vec<i32> {
    let (numbers, _) = packet.as_chunks();
    numbers.iter().copied().map(i32::from_be_bytes).collect()
}

const fn owned(effect: i32, lasts: i32, since: i64, total: i32) -> Owned {
    Owned {
        effect,
        lasts,
        since,
        total,
    }
}

/// User 1 has an effect for good and two that last, and a rank with one.
fn dressed(tables: &mut Tables) {
    rooms(tables);
    with(tables, 1, |account| {
        account.rank.effect = 102;
        account.effects = vec![owned(7, 0, -1, 1), owned(8, 1, -1, 1), owned(9, 60, 0, 3)];
    });
}

async fn choose(client: &mut Client, header: u16, effect: i32) {
    // The same is not heard twice within so long.
    tokio::time::sleep(Duration::from_millis(260)).await;
    client.say(header, |body| body.write_i32(effect)).await;
}

#[tokio::test]
async fn somebody_is_told_of_their_effects_and_comes_in_with_that_of_their_rank() {
    let world = World::with(dressed).await;
    let mut one = world.connect().await;
    one.offer("a-ticket-for-1").await;
    let all = one.until(ALL).await;
    let one_of = |numbers: [i32; 5], is_for_good: u8| {
        [&numbers.map(i32::to_be_bytes).concat()[..], &[is_for_good]].concat()
    };
    let right = [
        4_i32.to_be_bytes().to_vec(),
        one_of([7, 0, i32::MAX, 0, 0], 1),
        one_of([8, 0, 1, 1, -1], 0),
        // One of three was over long ago.
        one_of([9, 0, 60, 2, -1], 0),
        one_of([102, 0, i32::MAX, 0, 0], 1),
    ];
    assert_eq!(all, right.concat());
    assert_eq!(numbers(&one.until(WEARS).await), [102]);
    world
        .keeps(|tables| tables.effects_over.clone(), vec![(1, 9)])
        .await;
}

#[tokio::test]
async fn somebody_puts_on_what_they_have_until_it_is_over() {
    let world = World::with(dressed).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // They do not have this one.
    choose(&mut one, 1752, 5).await;
    choose(&mut one, 1752, 7).await;
    assert_eq!(numbers(&one.until(WORN).await)[0], 7);
    choose(&mut one, 1752, -1).await;
    choose(&mut one, 1752, 8).await;
    assert_eq!(one.until(WORN).await, [0, 0, 0, 8, 0, 0, 0, 1, 0]);
    assert_eq!(numbers(&one.until(OVER).await), [8]);
    world
        .keeps(
            |tables| (tables.effects_begun.clone(), tables.effects_over.clone()),
            (vec![(1, 7), (1, 8)], vec![(1, 9), (1, 8)]),
        )
        .await;
}

#[tokio::test]
async fn others_see_what_somebody_puts_on_and_takes_off() {
    let world = World::with(dressed).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    choose(&mut one, 1752, 7).await;
    let mut seen = Vec::new();
    while seen.last() != Some(&7) {
        seen.push(numbers(&two.until(SEEN).await)[1]);
    }
    choose(&mut one, 1752, -1).await;
    assert_eq!(numbers(&two.until(SEEN).await)[1], 0);
}
