//! What boxes want of the hotel: furniture that is not there yet, videos, an advertisement, and to send people
//! elsewhere.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::event::RoomEvent;
use polaris_server::furniture::StoredItem;
use polaris_server::room::Access;
use polaris_server::sample;

use crate::handouts::{boxes, lay};
use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const HOTEL_VIEW: u16 = 122;
const GONE_FROM_HAND: u16 = 159;
const GO_TO: u16 = 160;
const USERS: u16 = 374;
const BOUGHT: u16 = 869;
const LOOKS: u16 = 2429;
const WEARS: u16 = 1167;
const PUT_DOWN: u16 = 1534;
const THINGS: u16 = 1778;
const EVENT: u16 = 1840;
const NEW_THINGS: u16 = 2103;
const PICKED_UP: u16 = 2703;
const OUT_OF_DATE: u16 = 3151;
const LOOKS_LIKE: u16 = 3920;
const VIDEO: u16 = 8001;
const WATCHERS: u16 = 8002;
const HAS_VIDEOS: u16 = 8003;

/// The effect of whoever is sent to another room.
const PASSAGE: i32 = 234;

/// The usual rooms with a box in room 1 that waits for "hi", and one that does this then.
async fn world(behaviour: &'static str, setup: &str) -> World {
    World::with(boxes((behaviour, setup.to_owned()), None)).await
}

/// How many copies of article 7 somebody has in a room, or with them if it is 0.
fn copies(tables: &Tables, user: i32, room: i32) -> usize {
    let is_one =
        |item: &&StoredItem| (item.article, item.owner, item.place.room) == (7, user, room);
    tables.furniture.values().filter(is_one).count()
}

#[tokio::test]
async fn furniture_is_made_for_whoever_owns_the_room() {
    let setup = r#"{"baseItemId":7,"quantity":2,"placementMode":1,"storedX":3,"storedY":3,
        "rotation":0,"delay":0}"#;
    let world = world("wf_act_spawn_furni", setup).await;
    let [_one, mut two] = together(&world).await;
    talk(&mut two, "hi").await;
    for _ in 0..2 {
        let put_down = two.until(PUT_DOWN).await;
        // The last that is said of it is whose it is.
        assert!(put_down.ends_with(b"user-1"));
    }
    world.wait_for(|tables| copies(tables, 1, 1) == 2).await;
}

/// A box that puts furniture in room 1, which takes a while to be made. It has gone off, and the room is closed before
/// that is there.
async fn hurried() -> (World, Client) {
    let setup = r#"{"baseItemId":7,"quantity":3,"placementMode":1,"storedX":3,"storedY":3,
        "rotation":0,"delay":0}"#;
    let world = World::with(|tables| {
        boxes(("wf_act_spawn_furni", setup.to_owned()), None)(tables);
        with(tables, 1, |account| grant(account, "cmd_unload"));
        tables.makes_for = Duration::from_millis(300);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    heard(&mut one).await;
    (world, one)
}

fn is_made(tables: &Tables) -> bool {
    tables.book.iter().any(|line| line == "3 made for 1")
}

#[tokio::test]
async fn nobody_has_what_was_made_for_a_room_that_has_closed() {
    let (world, mut one) = hurried().await;
    talk(&mut one, ":unload").await;
    one.until(HOTEL_VIEW).await;
    world.change(|tables| assert!(!is_made(tables), "it takes longer"));
    world.wait_for(is_made).await;
    let there = |tables: &Tables| copies(tables, 1, 0) + copies(tables, 1, 1);
    world.wait_for(|tables| there(tables) == 0).await;
}

#[tokio::test]
async fn nobody_has_what_was_made_while_the_hotel_closed() {
    let (world, mut one) = hurried().await;
    let (memory, _) = tokio::join!(world.close(), one.farewell());
    let tables = memory.tables().unwrap();
    assert!(is_made(&tables));
    assert_eq!([copies(&tables, 1, 0), copies(&tables, 1, 1)], [0, 0]);
}

#[tokio::test]
async fn furniture_goes_back_to_its_owner_as_if_they_had_taken_it() {
    let setup = r#"{"items":[30],"mode":1,"furniSource":100,"delay":0}"#;
    let world = World::with(|tables| {
        boxes(("wf_act_pickup_furni", setup.to_owned()), None)(tables);
        let mut item = sample::stored(30, 1);
        (item.article, item.place.room) = (7, 1);
        (item.place.x, item.place.y) = (3, 3);
        tables.furniture.insert(30, item);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, "hi").await;
    two.until(PICKED_UP).await;
    one.until(NEW_THINGS).await;
    world.wait_for(|tables| copies(tables, 1, 0) == 1).await;
}

fn endows(amount: i32, is_taken: bool) -> String {
    let mode = i32::from(is_taken);
    format!(
        r#"{{"baseItemId":7,"quantity":{amount},"giveOrTake":{mode},"userSource":0,"delay":0}}"#
    )
}

#[tokio::test]
async fn people_get_furniture() {
    let world = world("wf_act_give_or_take_furni", &endows(3, false)).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut two, "hi").await;
    for header in [NEW_THINGS, BOUGHT, OUT_OF_DATE] {
        two.until(header).await;
    }
    world.wait_for(|tables| copies(tables, 2, 0) == 3).await;
}

#[tokio::test]
async fn people_have_their_furniture_yet_if_it_could_not_be_taken() {
    let world = World::with(|tables| {
        boxes(("wf_act_give_or_take_furni", endows(2, true)), None)(tables);
        for id in [31, 32] {
            let mut item = sample::stored(id, 2);
            item.article = 7;
            tables.furniture.insert(id, item);
        }
        tables.takes_nothing = true;
    })
    .await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut two, "hi").await;
    // It is gone, and then it is not.
    for _ in 0..2 {
        two.until(OUT_OF_DATE).await;
    }
    world.change(|tables| {
        assert_eq!(copies(tables, 2, 0), 2);
        tables.takes_nothing = false;
    });
    talk(&mut two, "hi").await;
    for id in ["31", "32"] {
        let gone = two.until(GONE_FROM_HAND).await;
        assert_eq!(number(&gone).to_string(), id);
    }
    world.wait_for(|tables| copies(tables, 2, 0) == 0).await;
}

#[tokio::test]
async fn people_lose_furniture_as_far_as_they_have_it() {
    let world = World::with(|tables| {
        boxes(("wf_act_give_or_take_furni", endows(2, true)), None)(tables);
        for id in 31..34 {
            let mut item = sample::stored(id, 2);
            item.article = 7;
            tables.furniture.insert(id, item);
        }
    })
    .await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut two, "hi").await;
    for id in ["31", "32"] {
        let gone = two.until(GONE_FROM_HAND).await;
        assert_eq!(number(&gone).to_string(), id);
    }
    two.until(OUT_OF_DATE).await;
    world.wait_for(|tables| copies(tables, 2, 0) == 1).await;
    talk(&mut two, "hi").await;
    two.until(OUT_OF_DATE).await;
    world.wait_for(|tables| copies(tables, 2, 0) == 0).await;
}

/// The next video somebody hears of: which it is, and who has started it.
async fn video(client: &mut Client) -> (String, String) {
    let body = client.until(VIDEO).await;
    let mut body = PacketReader::new(&body);
    let [video, by] = [(); 2].map(|()| body.read_string().unwrap().into_owned());
    (video, by)
}

fn pair(video: &str, by: &str) -> (String, String) {
    (video.to_owned(), by.to_owned())
}

async fn allow(client: &mut Client, are_allowed: bool) {
    client.breathe().await;
    client
        .say(8003, |body| body.write_i32(are_allowed.into()))
        .await;
}

async fn play(client: &mut Client, video: &str) {
    client
        .say(8001, |body| {
            body.write_string(video).unwrap();
            body.write_i32(1);
            body.write_string("next").unwrap();
        })
        .await;
}

#[tokio::test]
async fn a_box_shows_a_video_until_the_owner_leaves() {
    let setup = r#"{"delay":0,"video_id":"abc","auto_start":1}"#;
    let world = world("wf_act_play_youtube_sound", setup).await;
    let [mut one, mut two] = together(&world).await;
    assert_eq!(number(&two.until(HAS_VIDEOS).await), 0);
    talk(&mut two, "hi").await;
    heard(&mut two).await;
    assert!(!two.so_far().await.contains(&VIDEO), "there are none here");

    // Only its owner says whether there are any.
    allow(&mut two, true).await;
    allow(&mut one, true).await;
    assert_eq!(number(&two.until(HAS_VIDEOS).await), 1);
    world.wait_for(|tables| tables.rooms[&1].shows_videos).await;
    talk(&mut two, "hi").await;
    assert_eq!(video(&mut two).await, pair("abc", "user-1"));

    two.say(8002, |body| body.write_i32(1)).await;
    let watchers = two.until(WATCHERS).await;
    assert_eq!(watchers, [0, 0, 0, 1, 0, 0, 0, 2]);
    let mut three = world.log_in(3).await;
    three.go_to(1).await;
    assert_eq!(video(&mut three).await, pair("abc", "user-1"));
    assert_eq!(three.until(WATCHERS).await, watchers);

    one.go_to(2).await;
    assert_eq!(video(&mut three).await, pair("", ""));
    two.go_to(2).await;
    assert_eq!(number(&three.until(WATCHERS).await), 0);
}

#[tokio::test]
async fn whoever_has_rights_starts_a_video_and_the_owner_ends_all() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    allow(&mut one, true).await;
    two.until(HAS_VIDEOS).await;
    play(&mut two, "theirs").await;
    play(&mut one, "abc").await;
    assert_eq!(video(&mut two).await, pair("abc", "user-1"));
    tokio::time::sleep(Duration::from_millis(250)).await;
    allow(&mut one, false).await;
    assert_eq!(video(&mut two).await, pair("", ""));
}

/// How many times the database was to advertise a room.
fn asked_to_advertise(tables: &mut Tables) -> usize {
    let lines = tables.book.iter();
    lines.filter(|line| *line == "room 1 is advertised").count()
}

#[tokio::test]
async fn a_box_leaves_an_advertisement_alone_that_was_there_before() {
    let setup = r#"{"delay":0,"caption":"Party","description":"at my place","category":3}"#;
    let world = World::with(|tables| {
        boxes(("wf_act_set_room_ad", setup.to_owned()), None)(tables);
        tables.rooms.get_mut(&1).unwrap().event = Some(RoomEvent {
            title: "Before".to_owned(),
            text: String::new(),
            since: now() - 60,
            until: now() + 3,
            category: 1,
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    heard(&mut one).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(world.change(asked_to_advertise), 0);
    tokio::time::sleep(Duration::from_secs(3)).await;
    talk(&mut one, "hi").await;
    let is_new = |tables: &Tables| tables.rooms[&1].event.as_ref().unwrap().title == "Party";
    world.wait_for(is_new).await;
}

#[tokio::test]
async fn a_box_advertises_a_room_once() {
    let setup = r#"{"delay":0,"caption":"Party","description":"at my place","category":3}"#;
    let world = world("wf_act_set_room_ad", setup).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    talk(&mut one, "hi").await;
    world
        .wait_for(|tables| tables.rooms[&1].event.is_some())
        .await;
    let first = world.change(|tables| {
        let promotion = tables.rooms.get_mut(&1).unwrap().event.as_mut().unwrap();
        promotion.since -= 120;
        promotion.clone()
    });
    assert_eq!(first.until - first.since, 7320);
    talk(&mut one, "hi").await;
    heard(&mut one).await;
    world
        .keeps(|tables| tables.rooms[&1].event.clone(), Some(first))
        .await;
    assert_eq!(world.change(asked_to_advertise), 1);

    let mut two = world.log_in(2).await;
    let [_, event] = arrive(&mut two, 1).await;
    let mut event = PacketReader::new(&event);
    assert_eq!([(); 2].map(|()| event.read_i32().unwrap()), [1, 1]);
    assert_eq!(event.read_string().unwrap(), "user-1");
    assert_eq!([(); 2].map(|()| event.read_i32().unwrap()), [1, 1]);
    assert_eq!(event.read_string().unwrap(), "Party");
    assert_eq!(event.read_string().unwrap(), "at my place");
    assert_eq!(event.read_i32().unwrap(), 0, "minutes ago");
    assert!([118, 119, 120].contains(&event.read_i32().unwrap()));
    assert_eq!(event.read_i32().unwrap(), 3);
}

/// Goes to a room as far as hearing who is there. Gives that back, and what the room is advertised with.
async fn arrive(client: &mut Client, room: i32) -> [Vec<u8>; 2] {
    client.ask_for_room(room, "").await;
    let event = client.until(EVENT).await;
    client.say(2300, |_| {}).await;
    [client.until(USERS).await, event]
}

/// How the last of those somebody is told of has come in.
fn came_by(users: &[u8]) -> Vec<&'static str> {
    let text = String::from_utf8_lossy(users);
    let mut ways: Vec<&str> = vec!["room_network", "teleport", "door"];
    ways.retain(|way| text.contains(way));
    ways
}

/// Somebody is sent to room 2. Gives back how they come in there.
async fn sent(client: &mut Client) -> Vec<&'static str> {
    talk(client, "hi").await;
    let glows = client.until(WEARS).await;
    assert_eq!(glows[4..8], PASSAGE.to_be_bytes());
    assert_eq!(number(&client.until(GO_TO).await), 2);
    let [users, _] = arrive(client, 2).await;
    let glows = client.until(WEARS).await;
    assert_eq!(glows[4..8], PASSAGE.to_be_bytes(), "they still glow");
    came_by(&users)
}

fn sends(room: &str, furniture: &[i32]) -> String {
    format!(
        r#"{{"roomIdText":"{room}","delay":0,"userSource":0,"furniSource":100,"itemIds":{furniture:?}}}"#
    )
}

/// Something that people go by, in a room.
fn way(tables: &mut Tables, id: i32, behaviour: &str, state: &str, room: i32) {
    lay(tables, id, behaviour, String::new(), 3);
    let item = tables.furniture.get_mut(&id).unwrap();
    state.clone_into(&mut item.state);
    item.place.z = 0.0;
    item.place.room = room;
}

#[tokio::test]
async fn a_box_sends_people_to_a_room_by_its_number() {
    let world = world("wf_act_forward_user_to_room", &sends("2", &[])).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    assert_eq!(sent(&mut two).await, ["door"]);
}

#[tokio::test]
async fn a_box_sends_people_by_furniture_that_links_rooms() {
    let world = World::with(|tables| {
        boxes(("wf_act_teleport_to_room", sends("", &[30])), None)(tables);
        way(tables, 30, "information_terminal", "internalLink=2", 1);
    })
    .await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    assert_eq!(sent(&mut two).await, ["room_network"]);
}

#[tokio::test]
async fn a_box_sends_people_through_a_teleporter() {
    let world = World::with(|tables| {
        boxes(("wf_act_tele_room", sends("", &[30])), None)(tables);
        way(tables, 30, "teleport", "0", 1);
        way(tables, 31, "teleport", "0", 2);
        for (one, other) in [(30, 31), (31, 30)] {
            tables.furniture.get_mut(&one).unwrap().leads_to = Some(other);
        }
    })
    .await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    assert_eq!(sent(&mut two).await, ["teleport"]);
}

/// Whether somebody has been told anything of going elsewhere, once it could have been.
async fn has_been_sent(client: &mut Client) -> bool {
    tokio::time::sleep(Duration::from_millis(500)).await;
    let told = client.so_far().await;
    told.contains(&GO_TO) || told.contains(&WEARS)
}

#[tokio::test]
async fn nobody_is_sent_to_a_room_they_do_not_know_of() {
    let world = World::with(|tables| {
        boxes(("wf_act_tele_room", sends("2", &[])), None)(tables);
        tables.rooms.get_mut(&2).unwrap().access = Access::Invisible;
    })
    .await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut two, "hi").await;
    heard(&mut two).await;
    assert!(!has_been_sent(&mut two).await);
}

#[tokio::test]
async fn nobody_is_sent_twice_at_once() {
    let world = world("wf_act_tele_room", &sends("2", &[])).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    talk(&mut two, "hi").await;
    talk(&mut two, "hi").await;
    two.until(GO_TO).await;
    assert!(!two.so_far().await.contains(&GO_TO));
    let again = two.until(WEARS).await;
    assert_eq!(
        again[4..8],
        [0; 4],
        "they glow no more, and have not begun again"
    );
}

#[tokio::test]
async fn a_look_that_a_box_gives_is_gone_with_the_room() {
    let setup = r#"{"figure":"hd-180-7","delay":0,"userSource":0}"#;
    let world = world("wf_act_give_look", setup).await;
    let [mut one, mut two] = together(&world).await;
    for _ in 0..2 {
        talk(&mut two, "hi").await;
        assert_eq!(text(&mut two, LOOKS).await, "hd-180-7");
        one.until(LOOKS_LIKE).await;
    }
    let [users, _] = arrive(&mut two, 2).await;
    let users = String::from_utf8_lossy(&users).into_owned();
    assert!(!users.contains("hd-180-7"));
    world.change(|tables| {
        let mut book = tables.book.iter();
        assert!(!book.any(|line| line == "2 wears hd-180-7"));
    });
}

#[tokio::test]
async fn the_owner_hides_the_boxes_from_whoever_comes_in() {
    let world = World::with(|tables| {
        boxes(("wf_act_toggle_state", "{}".to_owned()), None)(tables);
        for user in [1, 2] {
            with(tables, user, |account| grant(account, "cmd_hidewired"));
        }
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut two, ":hidewired").await;
    let no = "You don't have permission to hide wireds in this room!";
    assert_eq!(line(&mut two, WHISPER).await, (no.to_owned(), 0));
    talk(&mut one, ":hidewired").await;
    let hidden = "Wired is now hidden.".to_owned();
    assert_eq!(line(&mut one, WHISPER).await, (hidden, 0));
    world.wait_for(|tables| tables.rooms[&1].hides_wired).await;
    let mut three = world.log_in(3).await;
    arrive(&mut three, 1).await;
    let things = three.until(THINGS).await;
    let count = |things: &[u8]| i32::from_be_bytes(things[things.len() - 4..].try_into().unwrap());
    assert_eq!(count(&things), 0, "there is nothing but boxes");
    talk(&mut one, ":hidewired").await;
    let shown = "Wired is now shown.".to_owned();
    assert_eq!(line(&mut one, WHISPER).await, (shown, 0));
    world.wait_for(|tables| !tables.rooms[&1].hides_wired).await;
}
