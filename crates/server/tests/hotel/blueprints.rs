//! Codes for the boxes of a room, and furniture that staff give themselves.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::Definition;
use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::chat::Word;
use polaris_server::{House, sample};
use serde_json::Value;

use crate::commons::shared;
use crate::guilds::{self, with_guild};
use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const GONE_FROM_HAND: u16 = 159;
const OPEN: u16 = 1830;
const NEW_THINGS: u16 = 2103;
const DONATED: u16 = 2920;
const OUT_OF_DATE: u16 = 3151;
const CODE: u16 = 10_096;
const REPORT: u16 = 10_097;

/// The boxes of room 1, and those user 1 has for room 5: one that lies there already, and one in no room.
const SAYS: i32 = 10;
const TELLS: i32 = 11;
const OTHER_SAYS: i32 = 50;
const SPARE: i32 = 60;

/// The usual rooms and another of user 1. In room 1 a box waits for a word, and one beside it says something.
fn filled(tables: &mut Tables) {
    rooms(tables);
    let mut other = sample::room(5);
    other.owner_id = 1;
    tables.rooms.insert(5, other);
    let behaviours = ["wf_trg_says_something", "wf_act_show_message", "default"];
    for (id, behaviour) in (1..).zip(behaviours) {
        let mut article = sample::article(id);
        article.definition = Arc::new(Definition {
            name: behaviour.to_owned(),
            sprite: 700 + id,
            kind: Kind::named(behaviour),
            height: 0.5,
            allows_stacking: true,
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
    }
    let copies = [
        (SAYS, 1, 1, 0.0, r#"{"key":"go"}"#),
        (TELLS, 2, 1, 0.5, r#"{"message":"hello there"}"#),
        (OTHER_SAYS, 1, 5, 0.0, ""),
        (SPARE, 2, 0, 0.0, ""),
    ];
    for (id, article, room, z, setup) in copies {
        let mut item = sample::stored(id, 1);
        item.article = article;
        item.place.room = room;
        (item.place.x, item.place.y, item.place.z) = (2, 2, z);
        setup.clone_into(&mut item.setup);
        tables.furniture.insert(id, item);
    }
}

async fn draw_up(client: &mut Client, version: i32) -> (i32, i32, String) {
    client.say(CODE, |body| body.write_i32(version)).await;
    let told = client.until(CODE).await;
    let mut body = PacketReader::new(&told);
    let [status, boxes] = [(); 2].map(|()| body.read_i32().unwrap());
    (status, boxes, body.read_string().unwrap().into_owned())
}

async fn send_code(client: &mut Client, code: &str, is_meant: bool) {
    client
        .say(REPORT, |body| {
            body.write_string(code).unwrap();
            body.write_i32(0);
            body.write_bool(true);
            body.write_bool(is_meant);
        })
        .await;
}

async fn report(client: &mut Client) -> Value {
    serde_json::from_str(&text(client, REPORT).await).unwrap()
}

/// What became of each box in a report.
fn fates(report: &Value) -> Vec<(i64, i64)> {
    let entries = report["entries"].as_array().unwrap().iter();
    let number = |entry: &Value, name: &str| entry[name].as_i64().unwrap();
    entries
        .map(|entry| (number(entry, "status"), number(entry, "itemId")))
        .collect()
}

/// Waits until somebody may send a code again.
async fn a_while() {
    tokio::time::sleep(Duration::from_millis(3_050)).await;
}

#[tokio::test]
async fn the_boxes_of_a_room_are_built_again_in_another() {
    let world = World::with(filled).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let (status, boxes, code) = draw_up(&mut one, 1).await;
    assert_eq!((status, boxes), (0, 2));

    one.go_to(5).await;
    a_while().await;
    send_code(&mut one, &code, false).await;
    let asked = report(&mut one).await;
    let expected = [(1, i64::from(OTHER_SAYS)), (2, i64::from(SPARE))];
    assert_eq!(fates(&asked), expected);
    assert_eq!(
        (&asked["confirmed"], &asked["placed"]),
        (&false.into(), &1.into())
    );
    assert_eq!(
        world.stored(SPARE, 0).await.setup,
        "",
        "nobody means it yet"
    );

    // It is too soon for another, and nothing is said of that.
    send_code(&mut one, &code, true).await;
    a_while().await;
    send_code(&mut one, &code, true).await;
    let before = one.all_before(REPORT).await;
    let headers: Vec<u16> = before.iter().map(|(header, _)| *header).collect();
    assert!(headers.contains(&GONE_FROM_HAND), "{headers:?}");
    assert!(!headers.contains(&OPEN), "no window opens for each of them");
    world
        .wait_for(|tables| {
            let is_set = |id: i32, what: &str| {
                let item = &tables.furniture[&id];
                item.place.room == 5 && item.setup.contains(what)
            };
            is_set(OTHER_SAYS, r#""key":"go""#) && is_set(SPARE, "hello there")
        })
        .await;
    let first = &world.stored(SAYS, 1).await.setup;
    assert_eq!(first, r#"{"key":"go"}"#, "the first room is as it was");
}

#[tokio::test]
async fn what_boxes_say_by_a_code_is_worded_as_by_hand() {
    let world = World::with(|tables| {
        filled(tables);
        tables.words.push(Word {
            text: "there".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let (_, _, code) = draw_up(&mut one, 1).await;
    one.go_to(5).await;
    a_while().await;
    send_code(&mut one, &code, true).await;
    let built = [(1, i64::from(OTHER_SAYS)), (2, i64::from(SPARE))];
    assert_eq!(fates(&report(&mut one).await), built);
    world
        .wait_for(|tables| {
            let says = &tables.furniture[&SPARE].setup;
            says.contains("hello bobba") && !says.contains("there")
        })
        .await;
}

#[tokio::test]
async fn a_code_is_for_whoever_may_set_the_boxes_of_a_room() {
    let world = World::with(filled).await;
    let [mut one, mut two] = together(&world).await;
    assert_eq!(draw_up(&mut two, 1).await, (1, 0, String::new()));
    a_while().await;
    send_code(&mut two, "OWS1:", true).await;
    let refused = report(&mut two).await;
    assert_eq!(
        (&refused["status"], &refused["confirmed"]),
        (&1.into(), &true.into())
    );

    // Nobody knows of another way to write them, or of this one.
    assert_eq!(draw_up(&mut one, 2).await, (6, 0, String::new()));
    a_while().await;
    send_code(&mut one, "hello", false).await;
    assert_eq!(report(&mut one).await["status"], 5);
}

/// Another box of theirs.
fn lay(tables: &mut Tables, (id, article, room): (i32, i32, i32), x: i32, setup: &str) {
    let mut item = sample::stored(id, 1);
    item.article = article;
    item.place.room = room;
    (item.place.x, item.place.y) = (x, 2);
    setup.clone_into(&mut item.setup);
    tables.furniture.insert(id, item);
}

#[tokio::test]
async fn what_boxes_go_by_outside_of_the_room_is_looked_up() {
    const INVITES: &str = r#"{"itemIds":[],"itemIds2":[],"intParams":[3],"text":"","furniSources":[],"userSources":[0],"variableId":"","quantifier":0,"delay":0}"#;
    let world = World::open(guilds::house(), |tables| {
        // Room 1 goes by a variable and a text of room 3, which is theirs as well.
        shared(tables);
        with_guild(tables);
        let mut article = sample::article(20);
        article.definition = Arc::new(Definition {
            kind: Kind::named("wf_act_invite_group"),
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
        lay(tables, (90, 20, 1), 0, INVITES);
        // There is no floor where some of it lies.
        for item in tables.furniture.values_mut() {
            item.place.x += 1;
        }
        let mut other = sample::room(5);
        other.owner_id = 1;
        tables.rooms.insert(5, other);
        for (id, article) in [(50, 2), (51, 3), (52, 20)] {
            lay(tables, (id, article, 5), 1, "");
        }
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let (status, _, code) = draw_up(&mut one, 1).await;
    assert_eq!(status, 0);
    one.go_to(5).await;
    a_while().await;
    send_code(&mut one, &code, true).await;
    let mut built = fates(&report(&mut one).await);
    built.retain(|(fate, _)| *fate != 3);
    built.sort_unstable();
    assert_eq!(built, [(1, 50), (1, 51), (1, 52)]);
    world
        .wait_for(|tables| {
            let says = |id: i32, what: &str| tables.furniture[&id].setup.contains(what);
            says(50, r#""sourceRoomId":3"#) && says(51, "closed") && says(52, r#""intParams":[3]"#)
        })
        .await;
}

async fn donate(client: &mut Client, sprite: i32, amount: i32) -> i32 {
    // It is asked for once in a second.
    tokio::time::sleep(Duration::from_millis(1_020)).await;
    client
        .say(2499, |body| {
            body.write_bool(false);
            body.write_i32(sprite);
            body.write_string("5").unwrap();
            body.write_i32(amount);
        })
        .await;
    number(&client.until(DONATED).await)
}

#[tokio::test]
async fn staff_give_themselves_furniture_if_the_hotel_lets_them() {
    let house = House {
        sundry: polaris_server::sundry::SundryCare {
            donates: Some(3),
            ..World::house().sundry
        },
        ..World::house()
    };
    let world = World::open(house, |tables| {
        filled(tables);
        with(tables, 1, |account| grant(account, "acc_debug"));
    })
    .await;
    let mut two = world.log_in(2).await;
    assert_eq!(donate(&mut two, 703, 1).await, 1, "they may not");
    let mut one = world.log_in(1).await;
    for (sprite, amount) in [(703, 0), (703, 4), (0, 1), (999, 1)] {
        assert_eq!(
            donate(&mut one, sprite, amount).await,
            2,
            "{sprite} {amount}"
        );
    }
    tokio::time::sleep(Duration::from_millis(1_020)).await;
    one.say(2499, |body| {
        body.write_bool(false);
        body.write_i32(703);
        body.write_string("5").unwrap();
        body.write_i32(3);
    })
    .await;
    one.until(NEW_THINGS).await;
    one.until(OUT_OF_DATE).await;
    assert_eq!(number(&one.until(DONATED).await), 0);
    let theirs = |tables: &Tables| {
        let items = tables.furniture.values();
        let new = items.filter(|item| item.article == 3 && item.owner == 1);
        // It is no poster, and so begins as it always does.
        new.map(|item| item.state.clone()).collect::<Vec<_>>()
    };
    world.keeps(theirs, vec![String::new(); 3]).await;

    // In most hotels nobody can.
    let world = World::with(|tables| {
        filled(tables);
        with(tables, 1, |account| grant(account, "acc_debug"));
    })
    .await;
    let mut one = world.log_in(1).await;
    assert_eq!(donate(&mut one, 703, 1).await, 1);
}
