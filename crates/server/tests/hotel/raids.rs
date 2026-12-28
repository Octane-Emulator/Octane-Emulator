//! Raids on a room, over a connection.

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::raid::{Guard, RaidCare, Trigger};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const SAVED: u16 = 958;
const MAY_PROTECT: u16 = 2671;
const PROTECTION: u16 = 3877;
const NOTICE: u16 = 1992;
const REFUSED: u16 = 899;
const FRONT: u16 = 122;

fn house() -> House {
    let mut house = World::house();
    house.raids = RaidCare {
        is_on: true,
        ..RaidCare::default()
    };
    house
}

/// Everybody but user 1 is new.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    for user in 1..=9 {
        let joined = if user == 1 { 0 } else { now() };
        with(tables, user, |account| account.joined = joined);
    }
}

const PROTECTED: Guard = Guard {
    is_on: true,
    sensitivity: 2,
    bans: false,
    bans_for: 3600,
    keeps_out: true,
    keeps_out_for: 900,
    keeps_out_from: 1,
};

async fn protect(client: &mut Client, room: i32, bans_for: i32, is_meant: bool) -> (i32, bool) {
    client
        .say(2170, |body| {
            body.write_i32(room);
            body.write_bool(true);
            for number in [2, 1, bans_for] {
                body.write_i32(number);
            }
            body.write_bool(true);
            body.write_i32(900);
            body.write_i32(1);
            body.write_bool(is_meant);
        })
        .await;
    let told = client.until(SAVED).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_i32().unwrap(), room);
    (body.read_i32().unwrap(), body.read_bool().unwrap())
}

#[tokio::test]
async fn an_owner_has_their_room_protected() {
    let world = World::open(house(), hotel).await;
    let mut owner = world.log_in(1).await;
    assert_eq!(protect(&mut owner, 1, 3600, true).await, (2, false));
    owner.go_to(1).await;
    assert_eq!(owner.until(MAY_PROTECT).await, [0, 0, 0, 1, 1]);
    tokio::time::sleep(std::time::Duration::from_millis(550)).await;
    assert_eq!(protect(&mut owner, 1, 3601, true).await, (4, false));
    tokio::time::sleep(std::time::Duration::from_millis(550)).await;
    assert_eq!(protect(&mut owner, 1, 3600, false).await, (5, false));
    tokio::time::sleep(std::time::Duration::from_millis(550)).await;
    assert_eq!(protect(&mut owner, 1, 3600, true).await, (0, true));
    let kept = world.change(|tables| tables.raids.guards[&1].0);
    assert!(kept.is_on && kept.bans);
    owner.say(2394, |body| body.write_i32(1)).await;
    let told = owner.until(PROTECTION).await;
    assert_eq!((number(&told), told[4]), (1, 1));

    let mut guest = world.log_in(2).await;
    guest.go_to(1).await;
    assert_eq!(guest.until(MAY_PROTECT).await, [0, 0, 0, 1, 0]);
    guest.say(2394, |body| body.write_i32(1)).await;
    assert_eq!(guest.until(MAY_PROTECT).await, [0, 0, 0, 1, 0]);
    assert_eq!(protect(&mut guest, 1, 3600, true).await, (3, false));
}

#[tokio::test]
async fn raiders_are_shown_out_and_kept_out() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.raids.guards.insert(1, (PROTECTED, 0));
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut crowd = Vec::new();
    for user in 2..=6 {
        let mut client = world.log_in(user).await;
        client.go_to(1).await;
        crowd.push(client);
    }
    let mut last = world.log_in(7).await;
    last.ask_for_room(1, "").await;
    last.until(FRONT).await;
    for client in &mut crowd {
        client.until(FRONT).await;
    }
    let told = owner.until(NOTICE).await;
    let mut body = PacketReader::new(&told);
    let name = body.read_string().unwrap();
    assert_eq!(name, "raid.protection.active_alert");
    owner.until(PROTECTION).await;
    let mut late = world.log_in(8).await;
    late.ask_for_room(1, "").await;
    assert_eq!(late.until(REFUSED).await, [0, 0, 0, 2, 0, 0]);
    let seen = world.change(|tables| tables.raids.seen.clone());
    assert_eq!(seen.len(), 1);
    assert_eq!((seen[0].0, seen[0].1), (1, Trigger::Entry));
    // The room closes once its owner has left, and the raid with it.
    owner.say(105, |_| {}).await;
    world
        .wait_for(|tables| {
            let ended = tables.raids.seen[0].2;
            ended.is_some_and(|ended| (ended.shown_out, ended.kept_out) == (6, 1))
        })
        .await;
}

#[tokio::test]
async fn a_room_that_is_not_protected_only_tells_its_owner() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        let guard = Guard {
            is_on: false,
            ..PROTECTED
        };
        tables.raids.guards.insert(1, (guard, 0));
    })
    .await;
    let mut owner = world.log_in(1).await;
    let mut crowd = Vec::new();
    for user in 2..=7 {
        let mut client = world.log_in(user).await;
        client.go_to(1).await;
        crowd.push(client);
    }
    let told = owner.until(NOTICE).await;
    let mut body = PacketReader::new(&told);
    let name = body.read_string().unwrap();
    assert_eq!(name, "raid.protection.shadow_alert");
}

#[tokio::test]
async fn newcomers_who_all_talk_at_once_are_raiders_even_when_the_room_is_muted() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.raids.guards.insert(1, (PROTECTED, 0));
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    owner.say(3637, |_| {}).await;
    let mut crowd = Vec::new();
    for user in 2..=5 {
        let mut client = world.log_in(user).await;
        client.go_to(1).await;
        crowd.push(client);
    }
    for _ in 0..3 {
        for client in &mut crowd {
            client
                .say(1314, |body| {
                    body.write_string("hello").unwrap();
                    body.write_i32(0);
                    body.write_i32(-1);
                })
                .await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(700)).await;
    }
    for client in &mut crowd {
        client.until(FRONT).await;
    }
    let seen = world.change(|tables| tables.raids.seen.clone());
    assert_eq!((seen.len(), seen[0].1), (1, Trigger::Chat));
}
