//! Words that are filtered, and the rooms that staff pick to be seen.

use polaris_protocol::PacketReader;
use polaris_server::account::Grant;
use polaris_server::navigator::{ListMode, PublicCategory};

use crate::achievements::count;
use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const ROOM_DATA: u16 = 687;
const BANNED: u16 = 2937;
const OUTCOME: u16 = 3333;
const MASKED: u16 = 3883;

fn words(told: &[u8]) -> Vec<String> {
    let mut body = PacketReader::new(told);
    let count = body.read_i32().unwrap();
    (0..count)
        .map(|_| body.read_string().unwrap().into_owned())
        .collect()
}

async fn ban(client: &mut Client, room: i32, is_banned: bool, word: &str) {
    client
        .say(3001, |body| {
            body.write_i32(room);
            body.write_bool(is_banned);
            body.write_string(word).unwrap();
        })
        .await;
}

async fn list_banned(client: &mut Client) -> Vec<String> {
    client.say(1911, |body| body.write_i32(1)).await;
    words(&client.until(BANNED).await)
}

/// What has become of a word of somebody's own.
async fn mask(client: &mut Client, header: u16, word: &str) -> (i32, String) {
    client
        .say(header, |body| body.write_string(word).unwrap())
        .await;
    let told = client.until(OUTCOME).await;
    let mut body = PacketReader::new(&told);
    let outcome = body.read_i32().unwrap();
    (outcome, body.read_string().unwrap().into_owned())
}

#[tokio::test]
async fn the_owner_says_what_nobody_says_in_a_room() {
    let world = World::with(|tables| {
        rooms(tables);
        count(tables, &["SelfModRoomFilterSeen"]);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    ban(&mut one, 1, true, " Cheese ").await;
    ban(&mut one, 1, true, "Cheese").await;
    ban(&mut one, 1, true, "wine").await;
    ban(&mut one, 1, true, "  ").await;
    ban(&mut one, 2, true, "bread").await;
    assert_eq!(list_banned(&mut one).await, ["Cheese", "wine"]);
    talk(&mut two, "cheese and wine").await;
    assert_eq!(heard(&mut one).await, "bobba and bobba");

    ban(&mut one, 1, false, "wine").await;
    assert_eq!(list_banned(&mut one).await, ["Cheese"]);
    talk(&mut two, "cheese or wine").await;
    assert_eq!(heard(&mut one).await, "bobba or wine");
    world
        .wait_for(|tables| tables.banned_words[&1] == ["Cheese"])
        .await;

    // Somebody else may neither change nor see them.
    two.say(1911, |body| body.write_i32(1)).await;
    ban(&mut two, 1, true, "bread").await;
    talk(&mut two, "bread").await;
    assert!(!two.so_far().await.contains(&BANNED));
    assert_eq!(heard(&mut one).await, "bread");
}

#[tokio::test]
async fn somebody_says_what_they_do_not_want_to_read() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    assert_eq!(mask(&mut one, 68, " Wine").await, (1, "wine".into()));
    assert_eq!(mask(&mut one, 68, "WINE").await, (0, "wine".into()));
    assert_eq!(mask(&mut one, 68, " ").await, (0, String::new()));
    one.say(145, |_| {}).await;
    assert_eq!(words(&one.until(MASKED).await), ["wine"]);
    talk(&mut two, "Wine").await;
    assert_eq!(heard(&mut two).await, "Wine");
    assert_eq!(heard(&mut one).await, "bobba");

    assert_eq!(mask(&mut one, 1996, "wine").await, (3, "wine".into()));
    assert_eq!(mask(&mut one, 1996, "wine").await, (0, "wine".into()));
    talk(&mut two, "Wine").await;
    assert_eq!(heard(&mut one).await, "Wine");
    let kept = ["1 masks wine", "1 minds no more wine"].map(str::to_owned);
    let words = |tables: &Tables| -> Vec<String> {
        let mut book = tables.book.clone();
        book.retain(|line| line.contains("wine"));
        book
    };
    world.keeps(words, kept.to_vec()).await;
}

#[tokio::test]
async fn staff_pick_a_room_and_let_go_of_it() {
    let world = World::with(|tables| {
        rooms(tables);
        count(tables, &["Spr"]);
        tables.directory.publics.push(PublicCategory {
            id: 1,
            name: "Picked".into(),
            mode: ListMode::List,
            order: 1,
            rooms: Vec::new(),
        });
        with(tables, 2, |two| {
            let may = "acc_staff_pick".to_owned();
            two.rank.permissions.insert(may, Grant::Held);
        });
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    one.say(1918, |body| body.write_i32(1)).await;
    two.say(1918, |body| body.write_i32(1)).await;
    two.until(ROOM_DATA).await;
    world
        .wait_for(|tables| tables.rooms[&1].is_staff_pick)
        .await;
    two.say(1918, |body| body.write_i32(1)).await;
    two.until(ROOM_DATA).await;
    world
        .wait_for(|tables| !tables.rooms[&1].is_staff_pick)
        .await;
}
