//! People making songs, over a connection; and the games that are played elsewhere.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::furniture::{Category, Make};
use polaris_server::navigator::{ListMode, PublicCategory};
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const SONGS: u16 = 9430;
const REFUSED: u16 = 9431;
const NEW_THINGS: u16 = 2103;
const GONE: u16 = 159;
const FOLLOW: u16 = 160;
const ALERT: u16 = 3801;

fn studio(tables: &mut Tables) {
    rooms(tables);
    let mut disc = sample::article(2);
    Arc::make_mut(&mut disc.definition).kind = Kind::named("musicdisc");
    disc.category = Category::Song;
    disc.make = Make::Disc;
    tables.catalogue = vec![sample::article(1), disc];
    tables.money.insert((1, 5), 30);
}

/// The names of the songs somebody has, and how long each lasts.
async fn songs(client: &mut Client) -> Vec<(String, i32)> {
    let packet = client.until(SONGS).await;
    let mut body = PacketReader::new(&packet);
    let care = [(); 3].map(|()| body.read_i32().unwrap());
    assert_eq!(care, [5, 5, 25]);
    let count = body.read_i32().unwrap();
    let mut song = || {
        body.read_i32().unwrap();
        let name = body.read_string().unwrap().into_owned();
        body.read_string().unwrap();
        (name, body.read_i32().unwrap())
    };
    (0..count).map(|_| song()).collect()
}

#[tokio::test]
async fn somebody_makes_a_song_changes_it_and_does_away_with_it() {
    let world = World::with(studio).await;
    let mut one = world.log_in(1).await;
    one.say(3150, |_| {}).await;
    one.until(994).await;

    one.say(9331, |body| body.write_string("My\nsong").unwrap())
        .await;
    one.until(NEW_THINGS).await;
    assert_eq!(songs(&mut one).await, [("My song".to_owned(), 2)]);

    let change = async |one: &mut Client, song: i32, notes: &str| {
        let notes = notes.to_owned();
        one.say(9332, move |body| {
            body.write_i32(song);
            body.write_string("Ours").unwrap();
            body.write_string(&notes).unwrap();
        })
        .await;
    };
    change(&mut one, 50, "1:4,9:").await;
    assert_eq!(songs(&mut one).await, [("Ours".to_owned(), 18)]);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    change(&mut one, 50, "nothing").await;
    assert_eq!(number(&one.until(REFUSED).await), 4);

    // The second one costs more than they have left.
    one.say(9331, |body| body.write_string("More").unwrap())
        .await;
    assert_eq!(number(&one.until(REFUSED).await), 3);

    one.say(9333, |body| body.write_i32(50)).await;
    one.until(GONE).await;
    assert_eq!(songs(&mut one).await, []);
    world
        .wait_for(|tables| !tables.furniture.contains_key(&500))
        .await;
}

#[tokio::test]
async fn nobody_changes_the_song_of_somebody_else() {
    let world = World::with(studio).await;
    let mut two = world.log_in(2).await;
    two.say(9333, |body| body.write_i32(50)).await;
    assert_eq!(number(&two.until(REFUSED).await), 5);
}

#[tokio::test]
async fn there_are_no_games_and_no_rooms_to_hop_to() {
    let world = World::with(studio).await;
    let mut one = world.log_in(1).await;
    one.say(1458, |body| body.write_i32(3)).await;
    one.until(444).await;
    one.say(3171, |body| body.write_i32(7)).await;
    assert_eq!(number(&one.until(2893).await), 7);
    one.say(3736, |body| {
        body.write_i32(0);
        body.write_i32(0);
    })
    .await;
    one.until(ALERT).await;
}

#[tokio::test]
async fn somebody_hops_to_a_room_of_the_hotel() {
    let world = World::with(|tables| {
        studio(tables);
        tables.directory.publics = vec![PublicCategory {
            id: 4,
            rooms: vec![1, 2],
            name: "Ours".to_owned(),
            mode: ListMode::List,
            order: 0,
        }];
    })
    .await;
    let mut one = world.log_in(1).await;
    one.say(3736, |body| {
        body.write_i32(4);
        body.write_i32(2);
    })
    .await;
    assert_eq!(number(&one.until(FOLLOW).await), 2);
}
