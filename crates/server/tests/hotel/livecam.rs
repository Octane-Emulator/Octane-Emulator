//! The livecam: rooms that are watched from outside, over a connection.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::livecam::LivecamCare;
use polaris_server::room::Access;
use serde_json::json;
use tokio::time::{sleep, timeout};

use crate::memory::Tables;
use crate::people::*;
use crate::settings::{WISH, Wish, set};
use crate::world::{Client, World, number};

const LOGGED_IN: u16 = 2491;
const ON_AIR: u16 = 10325;
const OPENED: u16 = 758;
const SCORE: u16 = 482;
const USERS: u16 = 374;
const TALK: u16 = 1446;
const WHISPER: u16 = 2704;
const GONE: u16 = 2661;
const HANDS: u16 = 5104;

const OFF: &str = "The livecam is off or too many tickets are waiting";

/// It shows both rooms, the second first.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.filmed = vec![2, 1];
}

async fn filmed(care: LivecamCare, fill: impl FnOnce(&mut Tables)) -> World {
    let mut house = World::house();
    house.livecam = care;
    World::open(house, fill).await
}

fn on() -> LivecamCare {
    LivecamCare {
        is_on: true,
        ..LivecamCare::default()
    }
}

async fn ticket(world: &World, user: i32) -> String {
    let (status, answer) = world.order("livecamticket", json!({"user_id": user})).await;
    assert_eq!(status, 0, "{answer}");
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
    answer["ticket"].as_str().unwrap().to_owned()
}

/// Somebody begins to watch.
async fn watcher(world: &World, user: i32) -> Client {
    let mut client = world.connect().await;
    client.offer(&ticket(world, user).await).await;
    client
}

/// The room that is on, what it is called, how long it is still on and how many are in it.
fn what_is_on(body: &[u8]) -> (i32, String, i32, i32) {
    let mut body = PacketReader::new(body);
    let (room, name) = (body.read_i32().unwrap(), body.read_string().unwrap());
    body.read_string().unwrap();
    let left = body.read_i32().unwrap();
    body.read_i32().unwrap();
    (room, name.into_owned(), left, body.read_i32().unwrap())
}

/// What somebody is told until nothing has come for a while.
async fn all_told(client: &mut Client) -> Vec<u16> {
    let mut told = Vec::new();
    while let Ok(Ok((header, _))) = timeout(Duration::from_millis(400), client.next()).await {
        told.push(header);
    }
    told
}

#[tokio::test]
async fn a_room_is_watched_by_somebody_who_is_nobody() {
    let world = filmed(on(), hotel).await;
    let mut inside = world.log_in(1).await;
    inside.go_to(2).await;

    let mut outside = watcher(&world, 7).await;
    assert_eq!(outside.next().await.unwrap().0, LOGGED_IN);
    let (header, body) = outside.next().await.unwrap();
    assert_eq!(header, ON_AIR);
    let (room, _, left, people) = what_is_on(&body);
    assert_eq!((room, people), (2, 1));
    assert!((29..=30).contains(&left), "{left}");

    // Another room than the one that is on is not shown, and nothing before they have come in.
    outside.ask_for_room(1, "").await;
    outside.say(2300, |_| {}).await;
    outside.ask_for_room(2, "").await;
    assert_eq!(outside.next().await.unwrap().0, OPENED);
    let told = all_told(&mut outside).await;
    assert_eq!(told.last(), Some(&SCORE), "{told:?}");
    outside.say(2300, |_| {}).await;
    let told = all_told(&mut outside).await;
    assert!(told.contains(&USERS), "{told:?}");
    assert!(told.contains(&HANDS), "{told:?}");
    // It is told once.
    outside.say(2300, |_| {}).await;
    assert_eq!(all_told(&mut outside).await, [] as [u16; 0]);

    // What is said cannot be read, and what is whispered is not heard of.
    inside
        .say(1543, |body| {
            body.write_string("one a secret").unwrap();
            body.write_i32(0);
        })
        .await;
    inside
        .say(1314, |body| {
            body.write_string("hello there!").unwrap();
            body.write_i32(0);
        })
        .await;
    let before = outside.all_before(TALK).await;
    assert!(!before.iter().any(|(header, _)| *header == WHISPER));

    // Somebody comes in and is seen, and goes.
    let mut other = world.log_in(3).await;
    other.go_to(2).await;
    outside.until(USERS).await;
    other.ask_for_room(1, "").await;
    outside.until(GONE).await;

    // Nobody in the room knows of them.
    let told = inside.so_far().await;
    assert_eq!(told.iter().filter(|&&header| header == USERS).count(), 1);
    drop(outside);
    inside.so_far().await;
}

#[tokio::test]
async fn what_is_said_reaches_them_in_made_up_words() {
    let world = filmed(on(), hotel).await;
    let mut inside = world.log_in(1).await;
    inside.go_to(2).await;
    let mut outside = watcher(&world, 7).await;
    outside.until(ON_AIR).await;
    outside.ask_for_room(2, "").await;
    outside.say(2300, |_| {}).await;
    outside.until(HANDS).await;
    inside
        .say(1314, |body| {
            body.write_string("hello there!").unwrap();
            body.write_i32(0);
        })
        .await;
    let body = outside.until(TALK).await;
    let mut body = PacketReader::new(&body);
    body.read_i32().unwrap();
    let said = body.read_string().unwrap();
    assert_eq!(said, polaris_game::gibberish("hello there!"));
    assert!(said.ends_with('!') && !said.contains("hello"), "{said}");
}

#[tokio::test]
async fn a_room_nobody_is_in_opens_for_it() {
    let world = filmed(on(), |tables| {
        hotel(tables);
        tables.rooms.get_mut(&2).unwrap().access = Access::Password;
    })
    .await;
    let mut outside = watcher(&world, 7).await;
    let body = outside.until(ON_AIR).await;
    let (room, _, _, people) = what_is_on(&body);
    assert_eq!((room, people), (1, 0), "the other has a password");
    outside.ask_for_room(1, "").await;
    outside.until(OPENED).await;
    outside.say(2300, |_| {}).await;
    outside.until(HANDS).await;

    // Whoever goes in is seen to do so.
    let mut inside = world.log_in(1).await;
    inside.go_to(1).await;
    outside.until(USERS).await;
}

#[tokio::test]
async fn a_room_that_gets_a_doorbell_is_off_at_once() {
    let world = filmed(on(), |tables| {
        hotel(tables);
        tables.filmed = vec![1, 2];
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut outside = watcher(&world, 7).await;
    assert_eq!(number(&outside.until(ON_AIR).await), 1);
    outside.ask_for_room(1, "").await;
    outside.say(2300, |_| {}).await;
    outside.until(HANDS).await;
    set(&mut owner, Wish { access: 1, ..WISH }).await;
    assert_eq!(number(&outside.until(ON_AIR).await), 2);
    owner
        .say(3320, |body| {
            body.write_i32(1);
            body.write_i32(1);
        })
        .await;
    assert_eq!(all_told(&mut outside).await, [] as [u16; 0]);
}

#[tokio::test]
async fn the_next_room_is_on_when_the_time_of_one_is_over() {
    let world = filmed(LivecamCare { turn: 1, ..on() }, hotel).await;
    let mut outside = watcher(&world, 7).await;
    let mut rooms = Vec::new();
    for _ in 0..3 {
        rooms.push(number(&outside.until(ON_AIR).await));
    }
    assert_eq!(rooms, [2, 1, 2]);
}

#[tokio::test]
async fn a_room_that_is_on_alone_goes_on_being_watched() {
    let world = filmed(LivecamCare { turn: 1, ..on() }, |tables| {
        hotel(tables);
        tables.filmed = vec![2];
    })
    .await;
    let mut outside = watcher(&world, 7).await;
    outside.until(ON_AIR).await;
    outside.ask_for_room(2, "").await;
    outside.say(2300, |_| {}).await;
    outside.until(HANDS).await;
    assert_eq!(number(&outside.until(ON_AIR).await), 2);
    let mut inside = world.log_in(1).await;
    inside.go_to(2).await;
    outside.until(USERS).await;
}

#[tokio::test]
async fn with_no_room_to_show_they_are_told_so() {
    let world = filmed(on(), rooms).await;
    let mut outside = watcher(&world, 7).await;
    assert_eq!(number(&outside.until(ON_AIR).await), 0);
    world.change(|tables| tables.filmed = vec![99, 1]);
    while number(&outside.until(ON_AIR).await) != 1 {}
}

#[tokio::test]
async fn who_may_watch() {
    let world = World::with(hotel).await;
    let asked = json!({"user_id": 7});
    let answer = world.order("livecamticket", asked.clone()).await;
    assert_eq!(answer, (1, OFF.to_owned()));

    let world = filmed(on(), hotel).await;
    let nobody = world.order("livecamticket", json!({"user_id": 0})).await;
    assert_eq!(nobody.0, 1);
    assert!(nobody.1.contains("invalid user"), "{}", nobody.1);

    // A ticket is good for one, and one that was never handed out for nobody.
    let mut stranger = world.connect().await;
    stranger.offer("livecam.made-up").await;
    assert_eq!(stranger.farewell().await.0, [] as [u16; 0]);
    let once = ticket(&world, 7).await;
    let mut first = world.connect().await;
    first.offer(&once).await;
    first.until(ON_AIR).await;
    let mut second = world.connect().await;
    second.offer(&once).await;
    assert_eq!(second.farewell().await.0, [] as [u16; 0]);

    // Five wait to be used at most.
    for _ in 0..5 {
        ticket(&world, 8).await;
    }
    let answer = world.order("livecamticket", json!({"user_id": 8})).await;
    assert_eq!(answer, (1, OFF.to_owned()));
}

#[tokio::test]
async fn too_many_do_not_get_in_and_whoever_asks_too_much_goes() {
    let mut house = World::house();
    house.livecam = LivecamCare { viewers: 1, ..on() };
    (house.pace.per_kind, house.pace.global) = (1000, 1000);
    let world = World::open(house, hotel).await;
    let mut first = watcher(&world, 7).await;
    first.until(ON_AIR).await;
    let mut second = watcher(&world, 8).await;
    assert_eq!(second.farewell().await.0, [] as [u16; 0]);

    for _ in 0..301 {
        first.say(3320, |body| body.write_i32(1)).await;
    }
    first.farewell().await;
    // There is a place again.
    sleep(Duration::from_millis(50)).await;
    watcher(&world, 9).await.until(ON_AIR).await;
}
