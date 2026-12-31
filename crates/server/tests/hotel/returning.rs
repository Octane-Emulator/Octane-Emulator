//! People whose line drops, and who come back.

use std::time::Duration;

use octane_server::House;
use octane_server::returning::ReturnCare;

use crate::memory::Tables;
use crate::people::{rooms, talk, with};
use crate::world::{Client, World, number};

const COMES_IN: u16 = 2491;
const HOME: u16 = 2875;
const LAST_OF_GREETING: u16 = 1937;
const TALK: u16 = 1446;
const EFFECT: u16 = 1167;
const GONE: u16 = 2661;

fn house(waits_for: i32) -> House {
    let mut house = World::house();
    house.returning = ReturnCare {
        waits_for,
        ..House::default().returning
    };
    house
}

/// Offers a ticket the hotel is to have put back, until it takes it.
async fn come_back(world: &World, user: i32) -> (Client, Vec<u8>, Vec<u8>) {
    let ticket = format!("a-ticket-for-{user}");
    let mut client = world.connect().await;
    client.offer(&ticket).await;
    let greeting = client.until(COMES_IN).await;
    let home = client.until(HOME).await;
    client.until(LAST_OF_GREETING).await;
    (client, greeting, home)
}

/// The effect the next is said to wear, and by whom.
async fn effect(client: &mut Client) -> (i32, i32) {
    let body = client.until(EFFECT).await;
    (number(&body[..4]), number(&body[4..8]))
}

#[tokio::test]
async fn whoever_comes_back_in_time_is_still_where_they_were() {
    let world = World::open(house(30), rooms).await;
    let mut other = world.log_in(2).await;
    other.go_to(1).await;
    let mut client = world.log_in(1).await;
    client.go_to(1).await;
    world.people_in(1, 2).await;
    other.so_far().await;
    drop(client);
    let (unit, paused) = effect(&mut other).await;
    assert_eq!(paused, 170);

    let (mut client, greeting, home) = come_back(&world, 1).await;
    assert_eq!(greeting, [1, 0, 0, 0, 1, 0, 0], "in room 1, still");
    assert_eq!(number(&home[4..8]), 0, "and to go nowhere");
    assert_eq!(effect(&mut other).await, (unit, 0));

    talk(&mut other, "there you are").await;
    client.until(TALK).await;
    talk(&mut client, "here I am").await;
    let heard = other.until(TALK).await;
    let heard = if number(&heard[..4]) == unit {
        heard
    } else {
        other.until(TALK).await
    };
    assert_eq!(number(&heard[..4]), unit, "as who they were");
    assert!(!other.so_far().await.contains(&GONE));

    let (store, ..) = tokio::join!(world.close(), client.farewell(), other.farewell());
    let tables = store.tables.lock().unwrap();
    assert_eq!(tables.returning.calls, [1]);
    let lines = tables.book.iter().filter(|line| line.starts_with("1 "));
    let lines: Vec<&String> = lines
        .filter(|line| *line == "1 in" || *line == "1 out")
        .collect();
    assert_eq!(lines, ["1 in", "1 out"], "they came and went once");
}

#[tokio::test]
async fn they_can_lose_it_again_and_again() {
    let world = World::open(house(30), rooms).await;
    let mut client = world.log_in(1).await;
    client.go_to(1).await;
    for _ in 0..3 {
        drop(client);
        tokio::time::sleep(Duration::from_millis(50)).await;
        let greeting;
        (client, greeting, _) = come_back(&world, 1).await;
        assert_eq!(greeting[..5], [1, 0, 0, 0, 1]);
    }
    talk(&mut client, "still here").await;
    client.until(TALK).await;
    world.people_in(1, 1).await;
}

#[tokio::test]
async fn a_line_that_drops_at_the_door_does_not_cost_the_ticket() {
    let world = World::open(house(30), rooms).await;
    world.change(|tables| {
        with(tables, 1, |_| {});
        tables.slow_to_let_in = Duration::from_millis(300);
    });
    let mut client = world.connect().await;
    client.offer("a-ticket-for-1").await;
    world.wait_for(|tables| tables.tickets.is_empty()).await;
    drop(client);
    world.wait_for(|tables| !tables.tickets.is_empty()).await;
    let (_client, greeting, _) = come_back(&world, 1).await;
    assert_eq!(greeting[..5], [0, 0, 0, 0, 0], "as they were never in");
}

#[tokio::test]
async fn a_line_that_is_dead_gives_way_to_another_with_the_same_ticket() {
    let world = World::open(house(30), rooms).await;
    let mut dead = world.log_in(1).await;
    dead.go_to(1).await;
    let (mut client, greeting, _) = come_back(&world, 1).await;
    assert_eq!(greeting[..5], [1, 0, 0, 0, 1]);
    dead.farewell().await;
    // That the first has closed by now is not taken for the second.
    tokio::time::sleep(Duration::from_millis(100)).await;
    talk(&mut client, "still here").await;
    client.until(TALK).await;
}

#[tokio::test]
async fn whoever_does_not_come_back_is_gone() {
    let world = World::open(house(1), rooms).await;
    let mut other = world.log_in(2).await;
    other.go_to(1).await;
    let mut client = world.log_in(1).await;
    client.go_to(1).await;
    world.people_in(1, 2).await;
    drop(client);
    other.until(GONE).await;
    world.wait_for(|tables| !tables.online.contains(&1)).await;

    // The ticket is good for longer than that, and brings them in as anybody else.
    let (_client, greeting, _) = come_back(&world, 1).await;
    assert_eq!(greeting[..5], [0, 0, 0, 0, 0]);
}

#[tokio::test]
async fn nobody_is_waited_for_who_says_goodbye_or_in_a_hotel_that_does_not() {
    for (waits_for, says_so) in [(30, true), (0, false)] {
        let world = World::open(house(waits_for), rooms).await;
        let mut client = world.log_in(1).await;
        client.go_to(1).await;
        if says_so {
            client.say(2445, |_| {}).await;
        } else {
            drop(client);
        }
        world.wait_for(|tables| !tables.online.contains(&1)).await;
        assert!(world.change(|tables| tables.tickets.is_empty()));
    }
}

#[tokio::test]
async fn whoever_is_thrown_out_meanwhile_does_not_come_back() {
    let world = World::open(house(30), rooms).await;
    let client = world.log_in(1).await;
    drop(client);
    let key = "a-ticket-for-1";
    world
        .wait_for(|tables| tables.tickets.contains_key(key))
        .await;
    let (status, _) = world
        .order("disconnect", serde_json::json!({"user_id": 1}))
        .await;
    assert_eq!(status, 0);
    world.wait_for(|tables| !tables.online.contains(&1)).await;
    let (_client, greeting, _) = come_back(&world, 1).await;
    assert_eq!(greeting[..5], [0, 0, 0, 0, 0], "as somebody new");
}

#[tokio::test]
async fn after_the_hotel_has_closed_a_token_brings_people_into_the_next() {
    let mut open = house(30);
    open.returning.tokens_last = Some(120);
    let world = World::open(open, rooms).await;
    world.change(|tables| with(tables, 1, |_| {}));
    let mut client = world.connect().await;
    client.offer("a-ticket-for-1").await;
    let greeting = client.until(COMES_IN).await;
    let token = String::from_utf8(greeting[7..].to_vec()).unwrap();
    assert_eq!(token.len(), 43);
    client.until(LAST_OF_GREETING).await;
    // It is written down in another line than that it is good, and either can be first if the hotel closes at once.
    let has_token = |tables: &Tables| tables.returning.tokens.contains_key(&1);
    world.wait_for(has_token).await;
    let (store, _) = tokio::join!(world.close(), client.farewell());
    let mut returning = std::mem::take(&mut store.tables.lock().unwrap().returning);
    assert!(returning.tokens[&1].1 > 0, "it is good by now");

    let mut open = house(30);
    open.returning.tokens_last = Some(120);
    let world = World::open(open, |tables| {
        rooms(tables);
        std::mem::swap(&mut tables.returning, &mut returning);
    })
    .await;
    for (ticket, is_good) in [("of-before", true), ("made-up", false)] {
        let mut client = world.connect().await;
        client
            .say(2419, |body| {
                body.write_string(ticket).unwrap();
                body.write_i32(1);
                body.write_string(&token).unwrap();
            })
            .await;
        if is_good {
            let greeting = client.until(COMES_IN).await;
            assert_eq!(greeting[..5], [0, 0, 0, 0, 0]);
            assert_ne!(
                greeting[7..],
                *token.as_bytes(),
                "with another for next time"
            );
        } else {
            client.farewell().await;
        }
    }
}
