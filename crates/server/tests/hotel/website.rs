//! The hotel's own website, over HTTP.

use std::time::{SystemTime, UNIX_EPOCH};

use octane_server::House;
use ring::hmac;
use serde_json::json;

use crate::reception::house_with;
use crate::world::{WebAnswer, World};

const CREDITS: u16 = 3475;

fn house(settings: &[(&str, &str)]) -> House {
    let settings = [&[("cms.api.enabled", "1")], settings].concat();
    House {
        website: octane_server::website::WebsiteCare::new(&crate::reception::settings(&settings)),
        ..house_with(&[])
    }
}

async fn hotel(settings: &[(&str, &str)], said: &[(&'static str, &'static str)]) -> World {
    let said = said.to_vec();
    World::open(house(settings), move |tables| {
        let keys = "site|the secret|economy:*,alertuser;other|x|users:*";
        tables
            .website
            .insert("cms.api.keys".to_owned(), keys.to_owned());
        for (name, value) in said {
            tables.website.insert(name.to_owned(), value.to_owned());
        }
    })
    .await
}

/// Asks something, signed with this secret.
async fn ask(world: &World, path: &str, body: &str, nonce: &str, secret: &str) -> WebAnswer {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let at = now.as_secs();
    let key = hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes());
    let said = format!("site\n{at}\n{nonce}\n{body}");
    let signature = format!("{:?}", hmac::sign(&key, said.as_bytes()));
    let signature = signature.trim_start_matches("Tag(").trim_end_matches(')');
    let headers = format!(
        "X-Cms-Key: site\r\nX-Cms-Timestamp: {at}\r\nX-Cms-Nonce: {nonce}\r\nX-Cms-Signature: {}\r\n",
        signature.rsplit(':').next().unwrap()
    );
    let method = if body.is_empty() { "GET" } else { "POST" };
    world.web(method, path, &headers, body).await
}

fn told(answer: &WebAnswer) -> (u16, &str) {
    (answer.status, answer.body["message"].as_str().unwrap())
}

#[tokio::test]
async fn a_website_that_signs_has_the_hotel_do_what_its_key_is_for() {
    let world = hotel(&[], &[]).await;
    let pong = world.look_at("/api/cms/ping").await;
    assert_eq!(
        (pong.status, pong.body),
        (200, json!({"status": 0, "message": "pong"}))
    );

    let mut client = world.log_in(7).await;
    let give = json!({"key": "Give_Credits", "data": {"user_id": 7, "credits": 25}}).to_string();
    let command = "/api/cms/command";
    let given = ask(&world, command, &give, "one", "the secret").await;
    assert_eq!(told(&given), (200, ""));
    client.until(CREDITS).await;
    let again = ask(&world, command, &give, "one", "the secret").await;
    assert_eq!(told(&again), (409, "unauthorized"));
    let forged = ask(&world, command, &give, "two", "a guess").await;
    assert_eq!(told(&forged), (401, "unauthorized"));

    for (body, expected) in [
        (
            json!({"key": "setrank", "data": {}}),
            (403, "command not in scope"),
        ),
        (
            json!({"key": "alertuser", "data": {"user_id": 7}}),
            (400, "invalid message"),
        ),
        (json!({"data": {}}), (400, "missing command key")),
        (json!([]), (400, "invalid json body")),
        (
            json!({"key": "givewireprize"}),
            (403, "command not in scope"),
        ),
        (
            json!({"key": "givewiredreward", "data": {"user_id": 7}}),
            (400, "invalid wired item"),
        ),
    ] {
        let body = body.to_string();
        let answer = ask(&world, command, &body, &body.replace('"', ""), "the secret").await;
        assert_eq!(told(&answer), expected, "{body}");
    }

    let commands = ask(&world, "/api/cms/commands", "", "list", "the secret").await;
    let commands: Vec<String> = serde_json::from_value(commands.body["commands"].clone()).unwrap();
    assert!(commands.contains(&"takecredits".to_owned()));
    assert!(commands.contains(&"alertuser".to_owned()));
    assert!(!commands.contains(&"setrank".to_owned()));
}

#[tokio::test]
async fn a_website_is_not_listened_to_from_elsewhere_or_too_often() {
    let world = hotel(&[("cms.api.allowed", "10.0.0.0/8")], &[]).await;
    let ping = "/api/cms/ping";
    assert_eq!(told(&world.look_at(ping).await), (403, "forbidden"));

    let slow = [
        ("cms.api.rate_limit.limit_for_period", "2"),
        ("cms.api.rate_limit.refresh_period_ms", "600000"),
    ];
    let world = hotel(&[], &slow).await;
    for expected in [(200, "pong"), (200, "pong"), (429, "rate limited")] {
        assert_eq!(told(&world.look_at(ping).await), expected);
    }

    let world = hotel(&[], &[("cms.api.require_tls", "1")]).await;
    let forwarded = |how: &str| format!("X-Forwarded-For: 1.2.3.4\r\nX-Forwarded-Proto: {how}\r\n");
    let plain = world.web("GET", ping, &forwarded("http"), "").await;
    assert_eq!(told(&plain), (403, "tls required"));
    let sealed = world.web("GET", ping, &forwarded("https"), "").await;
    assert_eq!(told(&sealed), (200, "pong"));

    let closed = World::with(|_| {}).await;
    assert_eq!(told(&closed.look_at(ping).await), (404, "cms api disabled"));
}
