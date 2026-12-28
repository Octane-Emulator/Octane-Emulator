//! Small things that have little to do with each other, over a connection.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::furniture::Place;
use polaris_server::sample;
use polaris_server::shop::Good;
use polaris_server::sundry::{Look, SundryCare};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const CLAIMED: u16 = 43;
const HAS_CLAIMED: u16 = 266;
const WRONG: u16 = 2772;
const DONATED: u16 = 2920;
const QUESTIONS: u16 = 2927;
const NOTICES: u16 = 3284;
const LOOKS: u16 = 9360;
const VALUES: u16 = 9400;
const DISCORD: u16 = 9472;
const ROOMS: u16 = 10_313;
const TAKEN_BACK: u16 = 10_315;
const NEW_THINGS: u16 = 2103;
const NEW_BADGE: u16 = 2493;
const NOTICE: u16 = 1992;
const FORWARD: u16 = 160;
const GONE: u16 = 1451;

fn house() -> House {
    let mut house = World::house();
    house.sundry = SundryCare {
        looks_last: 300,
        rare_currency: 5,
        shows_rooms: true,
        donates: Some(3),
    };
    house
}

/// User 1 has two pieces in room 1 and one in room 2, which is somebody else's.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![sample::article(4)];
    for (id, room) in [(10, 1), (11, 1), (12, 2)] {
        let mut item = sample::stored(id, 1);
        item.article = 4;
        item.place = Place {
            room,
            x: 2,
            y: 2,
            ..item.place
        };
        tables.furniture.insert(id, item);
    }
}

fn numbers(packet: &[u8]) -> Vec<i32> {
    let mut body = PacketReader::new(packet);
    let mut numbers = Vec::new();
    while !body.is_empty() {
        numbers.push(body.read_i32().unwrap());
    }
    numbers
}

async fn claim(client: &mut Client, name: &str) -> (i32, bool) {
    client
        .say(3935, |body| body.write_string(name).unwrap())
        .await;
    let told = client.until(CLAIMED).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_string().unwrap(), name);
    let outcome = body.read_i32().unwrap();
    let told = client.until(HAS_CLAIMED).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_string().unwrap(), name);
    (outcome, body.read_bool().unwrap())
}

#[tokio::test]
async fn a_client_is_told_what_it_asks() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        let looks = [("F", "hd-600-1"), ("M", "hd-180-1"), ("M", "hd-180-2")];
        tables.sundry.looks = looks
            .into_iter()
            .filter_map(|(gender, figure)| Look::new(gender, figure))
            .collect();
    })
    .await;
    let mut client = world.log_in(1).await;
    client.say(9360, |body| body.write_i32(1)).await;
    let told = client.until(LOOKS).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), 2);
    for expected in ["M", "hd-180-1", "F", "hd-600-1"] {
        assert_eq!(body.read_string().unwrap(), expected);
    }
    client.say(9300, |_| {}).await;
    assert_eq!(client.until(VALUES).await, [0; 4]);
    client.say(3235, |_| {}).await;
    client.until(NOTICES).await;
    client.say(1055, |_| {}).await;
    assert_eq!(client.until(DISCORD).await, [0; 8]);
    client
        .say(2774, |body| {
            body.write_i32(-1);
            for is_on in [true, false, true, false] {
                body.write_bool(is_on);
            }
        })
        .await;
    assert_eq!(client.until(DISCORD).await, [0, 0, 0, 0, 1, 0, 1, 0]);
    client.say(1055, |_| {}).await;
    assert_eq!(client.until(DISCORD).await, [0, 0, 0, 0, 1, 0, 1, 0]);
}

#[tokio::test]
async fn whoever_knows_everything_is_given_a_badge() {
    let world = World::open(house(), hotel).await;
    let mut client = world.log_in(1).await;
    let key = [1, 1, 1, 1, 1, 0, 1, 1, 2, 2, 0, 0, 0];
    for is_right in [false, true] {
        let ask = |body: &mut polaris_protocol::PacketWriter| {
            body.write_string("SafetyQuiz1").unwrap();
        };
        client.say(1296, ask).await;
        let told = client.until(QUESTIONS).await;
        let mut body = PacketReader::new(&told);
        body.read_string().unwrap();
        let asked: Vec<i32> = (0..body.read_i32().unwrap())
            .map(|_| body.read_i32().unwrap())
            .collect();
        assert_eq!(asked.len(), 5);
        client
            .say(3720, |body| {
                ask(body);
                body.write_i32(5);
                for &question in &asked {
                    let right = key[usize::try_from(question).unwrap()];
                    body.write_i32(if is_right { right } else { -1 });
                }
            })
            .await;
        let told = client.until(WRONG).await;
        let mut body = PacketReader::new(&told);
        body.read_string().unwrap();
        assert_eq!(body.read_i32().unwrap(), if is_right { 0 } else { 5 });
    }
    client.until(NEW_THINGS).await;
}

#[tokio::test]
async fn what_is_free_is_had_once() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        let goods = vec![
            Good::piece(4, String::new()),
            Good::Badge("PET17".to_owned()),
        ];
        tables.sundry.free.insert("box", goods);
    })
    .await;
    let mut client = world.log_in(1).await;
    client
        .say(3935, |body| body.write_string("box").unwrap())
        .await;
    client.until(NEW_THINGS).await;
    client.until(NEW_BADGE).await;
    assert_eq!(client.until(CLAIMED).await, *b"\0\x03box\0\0\0\0");
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(claim(&mut client, "box").await, (1, true));
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert_eq!(claim(&mut client, "nothing").await, (2, true));
}

#[tokio::test]
async fn whoever_tries_the_hotel_out_gives_themselves_things() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        with(tables, 1, |account| grant(account, "acc_debug"));
        with(tables, 2, |_| {});
    })
    .await;
    let sprite = sample::article(4).definition.sprite;
    let ask = |count: i32| {
        move |body: &mut polaris_protocol::PacketWriter| {
            body.write_bool(false);
            body.write_i32(sprite);
            body.write_string("").unwrap();
            body.write_i32(count);
        }
    };
    let mut other = world.log_in(2).await;
    other.say(2499, ask(1)).await;
    assert_eq!(other.until(DONATED).await, [0, 0, 0, 1]);
    let mut client = world.log_in(1).await;
    client.say(2499, ask(4)).await;
    assert_eq!(client.until(DONATED).await, [0, 0, 0, 2]);
    tokio::time::sleep(Duration::from_millis(1100)).await;
    client.say(2499, ask(2)).await;
    client.until(NEW_THINGS).await;
    client.until(NEW_THINGS).await;
    assert_eq!(client.until(DONATED).await, [0, 0, 0, 0]);
}

#[tokio::test]
async fn furniture_comes_back_from_rooms_open_and_closed() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        with(tables, 2, |_| {});
    })
    .await;
    let mut client = world.log_in(1).await;
    client.say(10_312, |_| {}).await;
    let told = client.until(ROOMS).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), 2);
    let mut inside = world.log_in(2).await;
    inside.go_to(1).await;
    client.say(10_314, |body| body.write_i32(1)).await;
    assert_eq!(numbers(&client.until(TAKEN_BACK).await), [1, 0, 2]);
    inside.until(GONE).await;
    client.until(NEW_THINGS).await;
    tokio::time::sleep(Duration::from_millis(3100)).await;
    client.say(10_314, |body| body.write_i32(2)).await;
    client.until(NEW_THINGS).await;
    assert_eq!(numbers(&client.until(TAKEN_BACK).await), [2, 0, 1]);
    tokio::time::sleep(Duration::from_millis(3100)).await;
    client.say(10_314, |body| body.write_i32(2)).await;
    assert_eq!(numbers(&client.until(TAKEN_BACK).await), [2, 2, 0]);
}

#[tokio::test]
async fn an_ambassador_finds_and_warns_people() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        with(tables, 1, |account| {
            account.rank.id = 7;
            grant(account, "acc_ambassador");
        });
        with(tables, 2, |_| {});
    })
    .await;
    let mut other = world.log_in(2).await;
    other.go_to(1).await;
    let mut client = world.log_in(1).await;
    client.go_to(1).await;
    client
        .say(9400, |body| body.write_string("USER-2").unwrap())
        .await;
    assert_eq!(numbers(&client.until(FORWARD).await), [1]);
    client.say(2996, |body| body.write_i32(2)).await;
    let told = other.until(NOTICE).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_string().unwrap(), "ambassador.alert.warning");
}
