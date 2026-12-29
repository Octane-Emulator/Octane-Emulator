//! What a website has done that the staff do from their own window, to people who are in the hotel.

use polaris_server::moderation::{Condition, Ticket};
use polaris_server::sample;
use serde_json::{Value, json};

use crate::guilds::house;
use crate::memory::Tables;
use crate::people::{grant, rooms, talk, text, together, with};
use crate::world::World;

const ALERT: u16 = 3801;
const HOME: u16 = 122;
const SETTINGS: u16 = 3297;
const ANSWER: u16 = 3796;
const CLOSED: u16 = 934;
const TICKET: u16 = 3609;
const CLOSING: u16 = 1050;

fn hotel(tables: &mut Tables) {
    rooms(tables);
    with(tables, 1, |account| grant(account, "acc_modtool_ticket_q"));
    tables.calls = vec![Ticket {
        id: 1,
        sender: (2, "user-2".to_owned()),
        reported: (3, "user-3".to_owned()),
        moderator: (-1, String::new()),
        room: 1,
        text: "Help".to_owned(),
        ..Ticket::default()
    }];
}

async fn keep_house(world: &World, errand: Value) -> (u8, String) {
    world.order("housekeeping", errand).await
}

fn answer(status: u8, message: &str) -> (u8, String) {
    (status, message.to_owned())
}

#[tokio::test]
async fn a_website_shows_somebody_out_of_their_room() {
    let world = World::open(house(), hotel).await;
    let [_one, mut two] = together(&world).await;
    let kick = json!({"action": "user.kick", "user_id": 2, "reason": "Go home"});
    assert_eq!(keep_house(&world, kick.clone()).await, answer(0, ""));
    two.until(HOME).await;
    assert_eq!(text(&mut two, ALERT).await, "Go home");
    // Nobody can be kept from it by what they may themselves.
    world.change(|tables| with(tables, 5, |account| grant(account, "acc_unkickable")));
    let _five = world.log_in(5).await;
    let refused = answer(1, "housekeeping.error.target_unkickable");
    let kick = json!({"action": "user.kick", "user_id": 5});
    assert_eq!(keep_house(&world, kick).await, refused);
}

#[tokio::test]
async fn whoever_calls_for_help_hears_from_a_website() {
    let world = World::open(house(), hotel).await;
    let [mut one, mut two] = together(&world).await;
    let list = json!({"action": "ticket.list"});
    let (status, tickets) = keep_house(&world, list.clone()).await;
    let tickets: Value = serde_json::from_str(&tickets).unwrap();
    assert_eq!((status, &tickets[0]["state"]), (0, &json!("open")));
    let pick = json!({"action": "ticket.pick", "ticket_id": 1, "user_id": 0});
    assert_eq!(keep_house(&world, pick).await, answer(0, ""));
    one.until(TICKET).await;
    let reply =
        json!({"action": "ticket.reply", "ticket_id": 1, "message": "On our way", "close": true});
    assert_eq!(keep_house(&world, reply).await, answer(0, ""));
    let said = two.until(ANSWER).await;
    assert!(said.ends_with(b"On our way"));
    two.until(CLOSED).await;
    assert_eq!(keep_house(&world, list).await, answer(0, "[]"));
    world
        .wait_for(|tables| tables.calls[0].condition == Condition::Closed)
        .await;
}

#[tokio::test]
async fn a_website_sets_the_room_people_are_in() {
    let world = World::open(house(), hotel).await;
    let [_one, mut two] = together(&world).await;
    let set = json!({"action": "room.settings", "room_id": 1, "description": "Mind the cat"});
    assert_eq!(keep_house(&world, set).await, answer(0, ""));
    two.until(SETTINGS).await;
    let name = sample::room(1).name;
    world
        .wait_for(|tables| {
            tables.rooms[&1].description == "Mind the cat" && tables.rooms[&1].name == name
        })
        .await;
    let alert = json!({"action": "hotel.alert", "recipient": "room:1", "message": "Fire!"});
    assert_eq!(keep_house(&world, alert).await, answer(0, ""));
}

#[tokio::test]
async fn a_website_closes_the_hotel_and_opens_it_again() {
    let world = World::open(house(), hotel).await;
    let mut two = world.log_in(2).await;
    let start =
        json!({"action": "hotel.maintenance", "mode": "start", "minutes": 5, "message": "Soon"});
    assert_eq!(keep_house(&world, start).await, answer(0, ""));
    two.until(CLOSING).await;
    let cancel = json!({"action": "hotel.maintenance", "mode": "cancel"});
    assert_eq!(keep_house(&world, cancel.clone()).await, answer(0, ""));
    let none = answer(1, "housekeeping.error.no_countdown");
    assert_eq!(keep_house(&world, cancel).await, none);
}

#[tokio::test]
async fn a_website_has_somebody_type_something() {
    let world = World::open(house(), hotel).await;
    let [mut one, _two] = together(&world).await;
    let typed = |user: i32, line: &str| {
        world.order("executecommand", json!({"user_id": user, "command": line}))
    };
    assert_eq!(typed(1, ":sit").await, answer(0, ""));
    // They may not, and do not hear so.
    let failed = answer(1, "command failed");
    assert_eq!(typed(1, ":hotelalert x").await, failed);
    assert_eq!(typed(1, ":nothing").await, failed);
    assert_eq!(
        typed(1, ":shutdown").await,
        answer(1, "command not allowed")
    );
    assert_eq!(typed(9, ":sit").await, answer(2, ""));
    talk(&mut one, "still here").await;
}
