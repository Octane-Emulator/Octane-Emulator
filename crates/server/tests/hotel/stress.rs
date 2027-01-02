//! Rooms that are filled to see how much the hotel, or a client, can carry.

use std::sync::Arc;
use std::time::Duration;

use octane_game::furniture::Kind;
use octane_server::furniture::Article;
use octane_server::house::House;
use octane_server::rcon::RconCare;
use octane_server::sample;
use octane_server::stress::StressLimits;
use serde_json::{Value, json};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{World, number};

const USERS: u16 = 374;
const GONE: u16 = 2661;

fn article(id: i32, kind: &str) -> Article {
    let mut article = sample::article(id);
    Arc::make_mut(&mut article.definition).kind = Kind::named(kind);
    article
}

fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![
        article(4, "default"),
        article(5, "roller"),
        article(6, "wf_trg_game_starts"),
        article(7, "wf_act_log"),
    ];
}

fn house() -> House {
    let limits = StressLimits {
        bots: 100,
        items: 100,
        rollers: 100,
        stacks: 100,
        events: 100,
        all: 200,
        lines: 100,
        seconds: 60,
    };
    House {
        rcon: Box::new(RconCare {
            stress: Some(limits),
            ..RconCare::default()
        }),
        brings_crowds: true,
        is_debugging: true,
        ..World::house()
    }
}

/// How the room does, once it does like this.
async fn status(world: &World, is_so: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..400 {
        let (outcome, told) = world.order("stressstatus", json!({"room_id": 1})).await;
        assert_eq!(outcome, 0, "{told}");
        let told: Value = serde_json::from_str(&told).unwrap();
        if is_so(&told) {
            return told;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("it never does");
}

fn full() -> Value {
    json!({
        "room_id": 1, "bots": 3, "items": 4, "rollers": 1, "wired_stacks": 2, "wired_events_per_second": 10,
        "chat_per_second": 10, "duration_seconds": 0, "seed": 7, "movement": true,
    })
}

#[tokio::test]
async fn a_program_fills_a_room_that_nobody_is_in_and_empties_it() {
    let world = World::open(house(), hotel).await;
    let no_run = (1, "room has no stress run".to_owned());
    assert_eq!(
        world.order("stressstatus", json!({"room_id": 1})).await,
        no_run
    );
    assert_eq!(
        world.order("stressstop", json!({"room_id": 1})).await,
        no_run
    );

    let (outcome, told) = world.order("stressstart", full()).await;
    assert_eq!(outcome, 0, "{told}");
    let started: Value = serde_json::from_str(&told).unwrap();
    assert_eq!(started["state"], "STARTING");
    assert_eq!(started["activeBots"], 0);
    assert_eq!(started["requestedWiredStacks"], 2);
    assert!(told.starts_with("{\"runId\":\""), "{told}");
    assert!(told.ends_with(",\"error\":\"\"}"), "{told}");

    let is_busy = |told: &Value| {
        told["messagesSent"].as_u64().unwrap() > 0
            && told["wiredEffectsExecuted"].as_u64().unwrap() > 0
            && told["roomCycleMs"].as_f64().unwrap() > 0.0
    };
    let active = status(&world, is_busy).await;
    assert_eq!(active["state"], "ACTIVE");
    assert_eq!(active["runId"], started["runId"]);
    assert_ne!(active["roomName"], "");
    let there = [
        "activeBots",
        "activeItems",
        "activeRollers",
        "activeWiredStacks",
    ];
    assert_eq!(
        there.map(|what| active[what].as_u64()),
        [3, 4, 1, 2].map(Some)
    );

    let again = (1, "room already has an active stress run".to_owned());
    assert_eq!(world.order("stressstart", full()).await, again);
    let (outcome, told) = world.order("stressstop", json!({"room_id": 1})).await;
    assert_eq!(outcome, 0);
    assert!(told.contains("\"state\":\"STOPPING\""), "{told}");
    let done = status(&world, |told| told["state"] == "COMPLETED").await;
    assert_eq!(there.map(|what| done[what].as_u64()), [0; 4].map(Some));
    // It can be filled again.
    assert_eq!(world.order("stressstart", full()).await.0, 0);
    status(&world, |told| told["state"] == "ACTIVE").await;
    let bots = world.change(|tables| tables.bots.len());
    assert_eq!(bots, 0, "none of them is written down");
}

#[tokio::test]
async fn a_program_is_told_why_a_room_is_not_filled() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables
            .catalogue
            .retain(|article| article.definition.id != 5);
    })
    .await;
    assert_eq!(world.order("stressstart", full()).await.0, 0);
    let failed = status(&world, |told| told["state"] == "FAILED").await;
    assert_eq!(failed["error"], "hotel has no roller furniture definition");

    let nowhere = json!({"room_id": 999, "bots": 1});
    assert_eq!(world.order("stressstart", nowhere).await.0, 0);
    for _ in 0..100 {
        let (_, told) = world.order("stressstatus", json!({"room_id": 999})).await;
        if told.contains("room not found") {
            assert!(told.contains("FAILED"));
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("it is never told");
}

#[tokio::test]
async fn no_program_fills_rooms_unless_the_hotel_says_so() {
    let world = World::with(hotel).await;
    let unknown = (1, "unknown command".to_owned());
    assert_eq!(world.order("stressstart", full()).await, unknown);
}

fn developers(tables: &mut Tables) {
    hotel(tables);
    with(tables, 1, |account| {
        for permission in ["acc_debug", "acc_supporttool", "cmd_debug_load"] {
            grant(account, permission);
        }
    });
    with(tables, 2, |account| grant(account, "acc_debug"));
}

#[tokio::test]
async fn a_crowd_walks_in_and_goes_again() {
    let world = World::open(house(), developers).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, ":debugload none").await;
    let usage = "Use :debugload, :debugload <amount> or :debugload clear.";
    told(&mut one, usage).await;
    talk(&mut one, ":debugload 12").await;
    let coming = "12 test bots are walking in. :debugload clear removes them.";
    let mut walked_in = 0;
    let mut is_told = false;
    while walked_in < 12 || !is_told {
        let (header, body) = one.next().await.unwrap();
        walked_in +=
            usize::from(header == USERS && String::from_utf8_lossy(&body).contains("Load test"));
        is_told |= header == WHISPER && String::from_utf8_lossy(&body).contains(coming);
    }
    talk(&mut one, ":debugload CLEAR").await;
    for _ in 0..12 {
        one.until(GONE).await;
    }
    told(&mut one, "12 test bots removed.").await;
}

#[tokio::test]
async fn a_crowd_only_comes_where_the_hotel_says_so() {
    let world = World::with(developers).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, ":debugload").await;
    let off = "The load test is switched off (emulator setting debug_load).";
    told(&mut one, off).await;
}

#[tokio::test]
async fn developers_send_themselves_packets_of_their_own() {
    let world = World::open(house(), developers).await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":test 4242 i:7 s:hi b:1").await;
    let body = one.until(4242).await;
    assert_eq!(number(&body), 7);
    assert_eq!(body[4..], [0, 2, b'h', b'i', 1]);
    // Whoever does not look after the hotel only says it.
    two.so_far().await;
    talk(&mut two, ":test 4242 i:7").await;
    assert_eq!(heard(&mut one).await, ":test 4242 i:7");
}

#[tokio::test]
async fn what_has_gone_wrong_is_shown_to_whoever_may_see_it() {
    const NOTES: u16 = 2035;
    let world = World::with(|tables| {
        hotel(tables);
        with(tables, 1, |account| grant(account, "cmd_errors"));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, ":errors").await;
    let shown = one.until(NOTES).await;
    assert!(String::from_utf8_lossy(&shown).contains("Nothing has gone wrong so far."));

    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut two, ":errors").await;
    told(&mut two, "You do not have permission to use this command.").await;
}
