//! How the hotel is doing, for those who may see it.

use serde_json::{Value, json};

use crate::memory::Tables;
use crate::people::{grant, rooms, with};
use crate::reception::text;
use crate::world::{Client, WebAnswer, World};

const PATH: &str = "/api/emustats";

/// Seven looks, and Eight and Nine are in as well.
async fn hotel(fill: impl FnOnce(&mut Tables)) -> (World, [Client; 3], String) {
    let world = World::open(World::house(), |tables| {
        rooms(tables);
        with(tables, 7, |account| grant(account, "acc_emustats"));
        fill(tables);
        tables.reception.enrol(7, "secret-7");
    })
    .await;
    let clients = [
        world.log_in(7).await,
        world.log_in(8).await,
        world.log_in(9).await,
    ];
    let ticket = json!({"ssoTicket": "a-ticket-for-7"});
    let let_in = world.send("/api/auth/sso-token", &ticket).await;
    let pass = text(&let_in.body, "accessToken").to_owned();
    (world, clients, pass)
}

async fn ask(world: &World, pass: &str, method: &str) -> WebAnswer {
    let head = format!("Authorization: Bearer {pass}\r\n");
    world.web(method, PATH, &head, "").await
}

/// Who is said to be in, and in which room.
fn people(page: &Value) -> Vec<(i64, i64)> {
    let people = page["users"].as_array().unwrap();
    let person = |who: &Value| (who["id"].as_i64().unwrap(), who["roomId"].as_i64().unwrap());
    people.iter().map(person).collect()
}

#[tokio::test]
async fn no_plugin_has_a_script_for_the_client() {
    let world = World::with(|_| {}).await;
    let ask = async |method, path| world.web(method, path, "", "").await;
    let list = ask("GET", "/api/client-plugins").await;
    assert_eq!((list.status, list.body), (200, json!({"plugins": []})));
    assert!(list.head.contains("no-cache"), "{}", list.head);
    assert_eq!(ask("GET", "/api/client-plugins/one.js").await.status, 404);
    assert_eq!(ask("POST", "/api/client-plugins").await.status, 405);
}

#[tokio::test]
async fn those_who_may_see_how_the_hotel_is_doing() {
    let (world, [_seven, _eight, mut nine], pass) = hotel(|_| {}).await;
    nine.settle_in(2).await;
    world.people_in(2, 1).await;

    assert_eq!(ask(&world, "", "GET").await.status, 401);
    let wrong_way = ask(&world, &pass, "POST").await;
    assert_eq!(wrong_way.status, 405);
    assert_eq!(text(&wrong_way.body, "error"), "Use GET.");
    assert_eq!(ask(&world, &pass, "HEAD").await.status, 200);

    let told = ask(&world, &pass, "GET").await;
    assert_eq!(told.status, 200);
    assert!(told.head.contains("no-store"), "{}", told.head);
    let page = told.body;
    assert_eq!(people(&page), [(7, 0), (8, 0), (9, 2)]);
    assert!(page["users"][0].get("credits").is_none());
    assert_eq!(page["rooms"].as_array().unwrap().len(), 1);
    let room = &page["rooms"][0];
    assert_eq!((&room["roomId"], &room["players"]), (&json!(2), &json!(1)));
    assert!(room["estimatedRamKb"].as_i64().unwrap() >= 12);
    assert!(text(room, "thread").starts_with("room-shard-"));

    let overview = &page["overview"];
    assert_eq!(overview["connectedPlayers"], 3);
    assert_eq!(overview["activeWebSocketSessions"], 3);
    assert_eq!(overview["loadedRooms"], 1);
    assert_eq!(overview["worstRoomCycleRoomId"], 2);
    assert!(overview["memoryUsedMb"].as_i64().unwrap() > 0);
    assert!(overview["memoryMaxMb"].as_i64().unwrap() > 0);
    let network = &page["network"];
    assert!(network["totalIncomingPackets"].as_i64().unwrap() > 3);
    assert!(network["totalOutgoingPackets"].as_i64().unwrap() > 3);
    assert!(network["dispatchSamples"].as_i64().unwrap() > 3);
    assert_eq!(page["databasePool"]["idleConnections"], 9);
    let asked = &page["persistenceOperations"];
    assert!(asked["succeeded"].as_i64().unwrap() > 0);
    assert_eq!(text(&page["health"]["checks"][1], "component"), "database");
    assert_eq!(
        text(&page["health"]["checks"][1], "detail"),
        "1/50 connections active"
    );
}

#[tokio::test]
async fn how_the_hotel_is_doing_is_not_for_everybody() {
    let (world, _clients, pass) = hotel(|tables| {
        with(tables, 7, |account| {
            account.rank.permissions.remove("acc_emustats");
        });
    })
    .await;
    let told = ask(&world, &pass, "GET").await;
    assert_eq!(told.status, 403);
    assert_eq!(text(&told.body, "error"), "Forbidden.");
}

#[tokio::test]
async fn who_hides_is_left_out_of_how_the_hotel_is_doing() {
    let shy = |tables: &mut Tables| {
        with(tables, 8, |account| {
            account.preferences.privacy.hides_online = true;
        });
        with(tables, 9, |account| {
            account.preferences.privacy.blocks_following = true;
        });
    };
    let (world, [_seven, _eight, mut nine], pass) = hotel(shy).await;
    nine.settle_in(2).await;
    world.people_in(2, 1).await;
    let page = ask(&world, &pass, "GET").await.body;
    assert_eq!(people(&page), [(7, 0), (9, 0)]);
    assert_eq!(page["overview"]["connectedPlayers"], 3);

    let (world, [_seven, _eight, mut nine], pass) = hotel(|tables| {
        shy(tables);
        with(tables, 7, |account| grant(account, "acc_can_stalk"));
    })
    .await;
    nine.settle_in(2).await;
    world.people_in(2, 1).await;
    let page = ask(&world, &pass, "GET").await.body;
    assert_eq!(people(&page), [(7, 0), (8, 0), (9, 2)]);
}
