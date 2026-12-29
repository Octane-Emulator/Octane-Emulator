//! Programs that get at the variables of rooms over the web, and boards that show them to people.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::Kind;
use polaris_game::{Definition, Held, ItemId, Keeper};
use polaris_protocol::PacketReader;
use polaris_server::{House, sample};
use serde_json::json;

use crate::memory::Tables;
use crate::people::*;
use crate::reception::house_with;
use crate::world::{Client, WebAnswer, World};

/// The furniture of room 1: a box that makes a variable, a board beside it, and the box with the keys.
const POINTS: i32 = 10;
const BOARD: i32 = 11;
const KEYS: i32 = 12;

const HOTEL_VIEW: u16 = 122;
const NOT_SET: u16 = 156;
const NEW_KEY: u16 = 59;
const BOARDS: u16 = 1494;
const ROWS: u16 = 3979;
const KEPT: u16 = 2933;

/// Somebody who has points and is not in.
const AWAY: i32 = 7;

fn key(sign: &str) -> String {
    sign.repeat(43)
}

/// The usual rooms, with those boxes in room 1, which is of user 1.
fn with_boxes(tables: &mut Tables) {
    rooms(tables);
    let keys = format!(
        r#"{{"itemId":{KEYS},"ownerId":1,"readKey":"{}","writeKey":"{}","bulkDelete":true}}"#,
        key("r"),
        key("w")
    );
    let board = concat!(
        r#"{"intParams":[0,2,0,1,-1,-1,0,0,0,0,2,2,0,0,3,0,0,0,0],"#,
        r#""variableIds":["0","0","0","0","0","0","0","0","0","0","0","0"],"#,
        r#""stringParam":"The best\t\tName\tPoints\t\t\t\t\t\t\t\t\t\t\t\t\t"}"#
    );
    let points = r#"{"variableName":"points","hasValue":true,"availability":10}"#;
    let copies = [
        (POINTS, "wf_var_user", (2, 2), points),
        (BOARD, "wf_xtra_var_leaderboard", (2, 2), board),
        (KEYS, "wf_xtra_var_web_api", (3, 3), &*keys),
    ];
    for ((id, behaviour, (x, y), setup), article) in copies.into_iter().zip(1..) {
        let mut made = sample::article(article);
        made.definition = Arc::new(Definition {
            kind: Kind::named(behaviour),
            height: 0.5,
            allows_walking: true,
            ..(*made.definition).clone()
        });
        tables.catalogue.push(made);
        let mut item = sample::stored(id, 1);
        item.article = article;
        item.place.room = 1;
        (item.place.x, item.place.y) = (x, y);
        item.place.z = if id == BOARD { 0.5 } else { 0.0 };
        setup.clone_into(&mut item.setup);
        tables.furniture.insert(id, item);
    }
    with(tables, AWAY, |_| {});
    let held = Held {
        number: Some(30),
        since: 1_000,
        changed: 2_000,
    };
    let place = (1, Keeper::Somebody(AWAY), ItemId::new(POINTS));
    tables.variables.insert(place, held);
}

async fn hotel() -> World {
    World::open(house_with(&[("wired.api.enabled", "1")]), with_boxes).await
}

async fn ask(world: &World, method: &str, path: &str, key: &str, body: &str) -> WebAnswer {
    let name = if method == "GET" { "Read" } else { "Write" };
    let headers = format!("X-Wired-{name}-Key: {key}\r\nContent-Type: application/json\r\n");
    let path = format!("/api/public/rooms/1/{path}");
    world.web(method, &path, &headers, body).await
}

#[tokio::test]
async fn a_program_reads_and_changes_what_people_have_in_a_room() {
    let world = hotel().await;
    let [_one, _two] = together(&world).await;
    let names = ask(&world, "GET", "variables", &key("r"), "").await;
    assert_eq!(names.status, 200);
    assert_eq!(
        names.body,
        json!({"users": ["points"], "furni": [], "global": []})
    );
    assert_eq!(names.header("Access-Control-Allow-Origin"), "*");
    assert_eq!(names.header("X-RateLimit-Remaining"), "59");
    assert!(!names.head.contains("Allow-Credentials"), "{}", names.head);

    let path = "variables/user/points/users/2";
    // Whoever is in the room is part of it, though they have nothing.
    let nothing = ask(&world, "GET", path, &key("r"), "").await;
    assert_eq!(nothing.status, 404);
    let given = ask(&world, "PUT", path, &key("w"), r#"{"value":5}"#).await;
    assert_eq!((given.status, &given.body["value"]), (200, &json!("5")));
    world
        .wait_for(|tables| {
            let place = (1, Keeper::Somebody(2), ItemId::new(POINTS));
            let held = tables.variables.get(&place);
            held.is_some_and(|held| held.number == Some(5))
        })
        .await;

    // Somebody who is not there keeps what they have, and is called what they are.
    let page = ask(&world, "GET", "variables/user/points/users", &key("r"), "").await;
    let told: Vec<_> = page.body["items"].as_array().unwrap().iter().collect();
    assert_eq!(told.len(), 2, "{}", page.body);
    assert_eq!(told[1]["name"], json!("user-7"));
    assert_eq!(told[1]["creation_time"], json!("1970-01-01T00:16:40Z"));
    let found = "variables_profile/user/users?name=user-7";
    let found = ask(&world, "GET", found, &key("r"), "").await;
    assert_eq!(found.body["user"]["id"], json!(AWAY), "{}", found.body);

    let wrong = ask(&world, "PUT", path, &key("r"), r#"{"value":5}"#).await;
    assert_eq!(wrong.body["error"], json!("wired.variables.key_invalid"));
}

#[tokio::test]
async fn a_room_that_nobody_is_in_is_opened_for_whoever_has_its_key() {
    let world = hotel().await;
    let wrong = ask(&world, "GET", "variables", &key("x"), "").await;
    assert_eq!(
        (wrong.status, &wrong.body["error"]),
        (403, &json!("wired.variables.key_invalid"))
    );
    let path = format!("variables/user/points/users/{AWAY}");
    let changed = ask(&world, "PATCH", &path, &key("w"), r#"{"add":-10}"#).await;
    assert_eq!(
        (changed.status, &changed.body["value"]),
        (200, &json!("20"))
    );
    // It is open now, and somebody can come in.
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let count = ask(
        &world,
        "GET",
        "variables/user/points/users/count",
        &key("r"),
        "",
    )
    .await;
    assert_eq!(count.body, json!({"count": 1}));
    let cleared = ask(
        &world,
        "POST",
        "variables/bulk-delete",
        &key("w"),
        r#"{"variables":["points"]}"#,
    )
    .await;
    assert_eq!(cleared.body, json!({"deleted": {"points": 1}}));
}

/// A hotel that closes rooms after a moment that it has only opened for programs.
async fn hasty_hotel(change: impl FnOnce(&mut Tables)) -> World {
    let house = House {
        stays_open_for: Duration::from_millis(300),
        ..house_with(&[("wired.api.enabled", "1")])
    };
    let fill = |tables: &mut Tables| {
        with_boxes(tables);
        change(tables);
    };
    World::open(house, fill).await
}

async fn how_many(world: &World) -> WebAnswer {
    let path = "variables/user/points/users/count";
    ask(world, "GET", path, &key("r"), "").await
}

#[tokio::test]
async fn a_room_that_was_only_opened_for_a_program_closes_and_opens_again() {
    // The hotel closes it before the room would do so by itself.
    assert!(World::house().stays_open_for < Duration::from_secs(30));
    let world = hasty_hotel(|_| ()).await;
    // Some of these come while it is open, some while it is closing and some after that.
    for _ in 0..12 {
        let count = how_many(&world).await;
        assert_eq!((count.status, count.body), (200, json!({"count": 1})));
        tokio::time::sleep(Duration::from_millis(130)).await;
    }
    let path = format!("variables/user/points/users/{AWAY}");
    let changed = ask(&world, "PUT", &path, &key("w"), r#"{"value":7}"#).await;
    assert_eq!(changed.status, 200);
    tokio::time::sleep(Duration::from_millis(1_500)).await;
    // Whoever comes in next finds it open, and as it was left.
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    tokio::time::sleep(Duration::from_millis(900)).await;
    let told = one.so_far().await;
    assert!(
        !told.contains(&HOTEL_VIEW),
        "they are still there: {told:?}"
    );
    let value = ask(&world, "GET", &path, &key("r"), "").await;
    assert_eq!(value.body["value"], json!("7"), "{}", value.body);
}

#[tokio::test]
async fn somebody_can_come_in_while_a_room_closes_behind_a_program() {
    for wait in [250, 300, 350, 600] {
        let world = hasty_hotel(|_| ()).await;
        let mut one = world.log_in(1).await;
        assert_eq!(how_many(&world).await.status, 200);
        tokio::time::sleep(Duration::from_millis(wait)).await;
        one.go_to(1).await;
        world.people_in(1, 1).await;
    }
}

#[tokio::test]
async fn a_room_can_be_deleted_that_is_only_open_for_a_program() {
    let house = house_with(&[("wired.api.enabled", "1")]);
    let world = World::open(house, with_boxes).await;
    let mut one = world.log_in(1).await;
    assert_eq!(how_many(&world).await.status, 200);
    one.say(532, |body| body.write_i32(1)).await;
    world
        .wait_for(|tables| !tables.rooms.contains_key(&1))
        .await;
    // What was in it is with its owner.
    world.stored(KEYS, 0).await;
    assert_ne!(how_many(&world).await.status, 200);
}

#[tokio::test]
async fn a_room_that_is_only_open_for_a_program_can_get_another_owner() {
    let world = hasty_hotel(|tables| {
        tables.ranks_of = (1..=2).map(|user| (user, 1)).collect();
    })
    .await;
    assert_eq!(how_many(&world).await.status, 200);
    let order = json!({"user_id": 2, "room_id": 1});
    let done = (0, "updated room owner".to_owned());
    assert_eq!(world.order("changeroomowner", order).await, done);
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    // The box is not of whoever has the room now.
    let refused = how_many(&world).await;
    assert_eq!(refused.body["error"], json!("wired.variables.api_disabled"));
}

#[tokio::test]
async fn a_hotel_has_no_such_thing_unless_it_says_so() {
    let world = World::open(house_with(&[]), with_boxes).await;
    for method in ["GET", "OPTIONS"] {
        let answer = ask(&world, method, "variables", &key("r"), "").await;
        assert_eq!(answer.status, 404);
    }
}

#[tokio::test]
async fn a_browser_is_told_what_a_page_may_send() {
    let world = hotel().await;
    let answer = ask(&world, "OPTIONS", "variables", "", "").await;
    assert_eq!(answer.status, 204);
    let methods = "GET, PUT, PATCH, DELETE, POST, OPTIONS";
    assert_eq!(answer.header("Access-Control-Allow-Methods"), methods);
    let headers = answer
        .head
        .lines()
        .filter(|line| line.starts_with("Access-Control-Allow-Headers"));
    assert_eq!(headers.count(), 1);
    let document = world.web("GET", "/api/public/api-docs", "", "").await;
    assert_eq!(document.body["openapi"], json!("3.0.3"));
}

async fn want_key(client: &mut Client, reads: bool) {
    client
        .say(2819, |body| {
            body.write_i32(KEYS);
            body.write_bool(reads);
        })
        .await;
}

#[tokio::test]
async fn whoever_has_the_box_has_a_new_key_made_and_the_old_one_is_good_no_more() {
    let world = hotel().await;
    let [mut one, mut two] = together(&world).await;
    want_key(&mut one, true).await;
    let told = one.until(NEW_KEY).await;
    let mut told = PacketReader::new(&told);
    assert_eq!(told.read_i32().unwrap(), KEYS);
    assert!(told.read_bool().unwrap());
    let new = told.read_string().unwrap().into_owned();
    assert_eq!(new.len(), 43);
    let before = ask(&world, "GET", "variables", &key("r"), "").await;
    let after = ask(&world, "GET", "variables", &new, "").await;
    assert_eq!((before.status, after.status), (403, 200));
    world
        .wait_for(|tables| tables.furniture[&KEYS].setup.contains(&new))
        .await;

    // Nobody else gets any, whatever they may do in the room.
    want_key(&mut two, true).await;
    want_key(&mut one, false).await;
    let told = one.so_far().await;
    assert!(!told.contains(&NEW_KEY) && !told.contains(&NOT_SET));
}

#[tokio::test]
async fn people_are_shown_who_has_the_most() {
    let world = hotel().await;
    let [mut one, _two] = together(&world).await;
    one.say(2833, |body| {
        body.write_i32(0);
        body.write_i32(0);
        body.write_string("0").unwrap();
        body.write_i32(0);
    })
    .await;
    let boards = one.until(BOARDS).await;
    let mut boards = PacketReader::new(&boards);
    let [count, number, revision] = [(); 3].map(|()| boards.read_i32().unwrap());
    assert_eq!((count, number, revision), (1, 1, 2));
    one.say(2833, |body| {
        body.write_i32(1);
        body.write_i32(2);
        body.write_string("user:10").unwrap();
        body.write_i32(1);
        body.write_i32(0);
    })
    .await;
    // Only the hotel knows who somebody is that is not there.
    let rows = one.until(ROWS).await;
    let mut rows = PacketReader::new(&rows);
    rows.read_i32().unwrap();
    rows.read_i32().unwrap();
    rows.read_string().unwrap();
    let numbers = [(); 5].map(|()| rows.read_i32().unwrap());
    assert_eq!(numbers, [0, 1, 1, 1, AWAY]);
    assert_eq!(rows.read_string().unwrap(), "user-7");
}

#[tokio::test]
async fn whoever_builds_sees_what_somebody_has_who_is_not_there() {
    let world = hotel().await;
    let [mut one, _two] = together(&world).await;
    one.say(2035, |body| {
        body.write_i32(1);
        body.write_i32(AWAY);
    })
    .await;
    let kept = one.until(KEPT).await;
    let mut kept = PacketReader::new(&kept);
    assert_eq!([(); 2].map(|()| kept.read_i32().unwrap()), [1, AWAY]);
    assert_eq!(kept.read_string().unwrap(), "user-7");
    kept.read_string().unwrap();
    assert_eq!(kept.read_i32().unwrap(), 1);
    assert_eq!(kept.read_string().unwrap(), "user:10");
    assert_eq!(kept.read_i32().unwrap(), 30);
}
