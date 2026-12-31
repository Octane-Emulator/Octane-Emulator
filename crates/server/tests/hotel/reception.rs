//! What a web page asks before anybody is in: over a real connection, on the port the game is on.

use std::collections::HashMap;
use std::time::Duration;

use octane_net::Origins;
use octane_server::House;
use octane_server::Settings;
use octane_server::account::Ban;
use octane_server::reception::ReceptionCare;
use octane_server::reception::records::{Bar, Story, Template};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::people::with;
use crate::world::World;

const LOGIN: &str = "/api/auth/login";
const LOGOUT: &str = "/api/auth/logout";
const REMEMBER: &str = "/api/auth/remember";
const REFRESH: &str = "/api/auth/refresh";
const REGISTER: &str = "/api/auth/register";
const EXCHANGE: &str = "/api/auth/sso-token";
const RENEW: &str = "/api/auth/token/renew";

/// These settings.
pub(crate) fn settings(all: &[(&str, &str)]) -> Settings {
    let settings = all.iter();
    let settings = settings.map(|&(name, value)| (name.to_owned(), value.to_owned()));
    Settings::new(settings.collect::<HashMap<_, _>>())
}

/// How a hotel is with these settings.
pub(crate) fn house_with(all: &[(&str, &str)]) -> House {
    House {
        reception: ReceptionCare::new(&settings(all)),
        ..World::house()
    }
}

/// A hotel with these settings, where user 7 has the password `secret-7`.
pub(crate) async fn hotel_with(settings: &[(&str, &str)]) -> World {
    World::open(house_with(settings), |tables| {
        tables.reception.enrol(7, "secret-7");
    })
    .await
}

pub(crate) async fn hotel() -> World {
    hotel_with(&[]).await
}

pub(crate) fn credentials() -> Value {
    json!({"username": "USER-7", "password": "secret-7"})
}

pub(crate) fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name]
        .as_str()
        .unwrap_or_else(|| panic!("no {name} in {value}"))
}

#[tokio::test]
async fn a_page_is_told_how_the_hotel_is_doing() {
    let world = hotel().await;
    let health = world.look_at("/api/health").await;
    assert_eq!((health.status, health.body), (200, json!({"status": "ok"})));
    let closed = world.look_at("/api/maintenance").await;
    assert_eq!(closed.body["enabled"], false);
    assert!(text(&closed.body, "message").starts_with("The hotel is currently"));
    let settings = world.look_at("/api/public-settings?a=b").await;
    let turnstile = json!({"turnstile": {"enabled": false, "sitekey": ""}});
    assert_eq!(settings.body, turnstile);
    assert!(
        settings
            .head
            .contains("Content-Type: application/json; charset=utf-8\r\n")
    );
}

#[tokio::test]
async fn a_page_that_asks_the_wrong_way_is_told_the_right_one() {
    let world = hotel().await;
    let wrong = world.look_at(LOGIN).await;
    assert_eq!(
        (wrong.status, text(&wrong.body, "error")),
        (405, "Use POST.")
    );
    let wrong = world.send("/api/health", &json!({})).await;
    assert_eq!(
        (wrong.status, text(&wrong.body, "error")),
        (405, "Use GET.")
    );
    assert_eq!(world.look_at("/api/nothing").await.status, 404);
    let wrong = world.web("POST", LOGIN, "", "[1").await;
    assert_eq!(
        (wrong.status, text(&wrong.body, "error")),
        (400, "Invalid JSON body.")
    );
    let wrong = world.web("POST", LOGIN, "", &" ".repeat(8193)).await;
    assert_eq!(
        (wrong.status, text(&wrong.body, "error")),
        (413, "Payload too large.")
    );
}

#[tokio::test]
async fn a_page_is_told_what_the_hotel_signs_with_and_always_the_same() {
    let world = hotel().await;
    let first = world.look_at("/api/auth/server-key").await;
    assert_eq!(first.status, 200);
    assert_eq!(text(&first.body, "algorithm"), "ECDSA-P256-SHA256");
    let key = text(&first.body, "publicKey");
    assert!(key.starts_with("MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE"));
    let again = world.look_at("/api/auth/server-key").await;
    assert_eq!(text(&again.body, "publicKey"), key);
    assert_eq!(
        world
            .web("POST", "/api/auth/server-key", "", "")
            .await
            .status,
        405
    );
}

#[tokio::test]
async fn somebody_logs_in_and_comes_in_with_the_ticket() {
    let world = hotel().await;
    let done = world.send(LOGIN, &credentials()).await;
    assert_eq!(done.status, 200, "{}", done.body);
    assert_eq!(text(&done.body, "username"), "user-7");
    assert!(text(&done.body, "ssoTicket").starts_with("nitro-"));
    assert_eq!(done.body.get("rememberToken"), None);
    assert!(done.body["accessTokenExpiresAt"].as_i64() > done.body["ssoTicketExpiresAt"].as_i64());

    let mut client = world.connect().await;
    client.offer(text(&done.body, "ssoTicket")).await;
    client.until(1937).await;
}

#[tokio::test]
async fn a_name_and_a_password_have_to_go_together() {
    let world = hotel().await;
    let missing = world.send(LOGIN, &json!({"username": "user-7"})).await;
    assert_eq!(
        (missing.status, text(&missing.body, "error")),
        (400, "Missing credentials.")
    );
    for name in ["user-7", "nobody"] {
        let wrong = json!({"username": name, "password": "wrong"});
        let wrong = world.send(LOGIN, &wrong).await;
        let error = text(&wrong.body, "error");
        assert_eq!(
            (wrong.status, error),
            (401, "Invalid Habbo name or password.")
        );
    }
}

#[tokio::test]
async fn whoever_guesses_too_often_has_to_wait() {
    let world = hotel().await;
    let wrong = json!({"username": "user-7", "password": "wrong"});
    for _ in 0..5 {
        assert_eq!(world.send(LOGIN, &wrong).await.status, 401);
    }
    let waits = world.send(LOGIN, &credentials()).await;
    assert_eq!(waits.status, 429);
    assert!(text(&waits.body, "error").starts_with("Too many attempts. Try again in 1"));
}

#[tokio::test]
async fn somebody_banned_is_told_why_and_until_when() {
    let world = hotel().await;
    let bar = |until| Bar {
        kind: "account".to_owned(),
        reason: "Rude".to_owned(),
        until,
    };
    world.change(|tables| tables.reception.bars.push((Ok(7), bar(2_000_000_000))));
    let banned = world.send(LOGIN, &credentials()).await;
    let ban = json!({
        "error": "Your account is temporarily banned.",
        "ban": {"type": "account", "reason": "Rude", "permanent": false, "expiresAt": 2_000_000_000},
    });
    assert_eq!((banned.status, banned.body), (403, ban));

    let everybody_there = Err("203.0.113.7".to_owned());
    world.change(|tables| tables.reception.bars = vec![(everybody_there, bar(9_000_000_000))]);
    let banned = world.send(LOGIN, &credentials()).await;
    let ban = json!({
        "error": "Your account has been permanently banned.",
        "ban": {"type": "account", "reason": "Rude", "permanent": true},
    });
    assert_eq!((banned.status, banned.body), (403, ban));
}

#[tokio::test]
async fn a_closed_hotel_only_lets_its_staff_log_in() {
    let mut house = World::house();
    house.maintenance.is_on = true;
    house.maintenance.message = "Painting.".to_owned();
    let world = World::open(house, |tables| tables.reception.enrol(7, "secret-7")).await;
    let closed = json!({"enabled": true, "message": "Painting."});
    assert_eq!(world.look_at("/api/maintenance").await.body, closed);
    let refused = world.send(LOGIN, &credentials()).await;
    let closed = json!({"error": "Painting.", "maintenance": true, "code": "maintenance"});
    assert_eq!((refused.status, refused.body), (503, closed));
    world.change(|tables| tables.reception.holder(7).rank = 5);
    assert_eq!(world.send(LOGIN, &credentials()).await.status, 200);
}

/// Logs in on a page that wants to be remembered.
pub(crate) async fn remembered(world: &World, by_cookie: bool) -> crate::world::WebAnswer {
    let mut wish = credentials();
    wish["remember"] = json!(true);
    wish["rememberCookie"] = json!(by_cookie);
    let done = world.send(LOGIN, &wish).await;
    assert_eq!(done.status, 200, "{}", done.body);
    done
}

#[tokio::test]
async fn a_page_comes_back_without_a_password_once_with_every_token() {
    let world = hotel().await;
    let first = remembered(&world, false).await;
    let first = json!({"rememberToken": text(&first.body, "rememberToken")});
    let back = world.send(REMEMBER, &first).await;
    assert_eq!(back.status, 200, "{}", back.body);
    assert!(text(&back.body, "ssoTicket").starts_with("nitro-"));
    assert_eq!(back.body["expiresAt"], back.body["rememberExpiresAt"]);

    let second = json!({"rememberToken": text(&back.body, "rememberToken")});
    let fresh = world.send(REFRESH, &second).await;
    assert_eq!(fresh.status, 200, "{}", fresh.body);
    assert_eq!(fresh.body.get("ssoTicket"), None);
    let third = json!({"rememberToken": text(&fresh.body, "rememberToken")});

    // Somebody has a copy of an old one, so none of them is good any more.
    let refused = world.send(REFRESH, &second).await;
    let error = text(&refused.body, "error");
    assert_eq!(
        (refused.status, error),
        (401, "Remember token invalid or expired.")
    );
    assert_eq!(world.send(REFRESH, &third).await.status, 401);
}

#[tokio::test]
async fn a_new_password_ends_what_was_remembered() {
    let world = hotel().await;
    let first = remembered(&world, false).await;
    let token = json!({"rememberToken": text(&first.body, "rememberToken")});
    world.change(|tables| tables.reception.holder(7).password.0.push('x'));
    assert_eq!(world.send(REMEMBER, &token).await.status, 401);
    world.change(|tables| {
        assert!(
            tables
                .reception
                .families
                .values()
                .all(|(_, family)| family.is_over)
        );
    });
}

#[tokio::test]
async fn a_page_may_keep_its_token_in_a_cookie() {
    let world = hotel().await;
    let first = remembered(&world, true).await;
    assert_eq!(first.body.get("rememberToken"), None);
    assert!(first.body["rememberExpiresAt"].is_i64());
    let cookie = first.header("Set-Cookie");
    assert!(
        cookie.ends_with("; Path=/api/auth; Secure; HTTPOnly; SameSite=Strict"),
        "{cookie}"
    );
    let cookie = cookie.split(';').next().unwrap();

    let back = world
        .web("POST", REFRESH, &format!("Cookie: {cookie}\r\n"), "")
        .await;
    assert_eq!(back.status, 200, "{}", back.body);
    assert_ne!(back.header("Set-Cookie").split(';').next(), Some(cookie));
    // It is spent, and the page is told to forget it.
    let refused = world
        .web("POST", REFRESH, &format!("Cookie: {cookie}\r\n"), "")
        .await;
    assert_eq!(refused.status, 401);
    assert!(
        refused
            .header("Set-Cookie")
            .starts_with("octane_remember=; Max-Age=0; ")
    );
    let missing = world.send(REFRESH, &json!({})).await;
    assert_eq!(
        (missing.status, text(&missing.body, "error")),
        (400, "Missing rememberToken.")
    );
}

#[tokio::test]
async fn somebody_who_is_banned_does_not_come_back() {
    let world = hotel().await;
    let first = remembered(&world, false).await;
    let bar = Bar {
        kind: "super".to_owned(),
        reason: String::new(),
        until: 2_000_000_000,
    };
    world.change(|tables| tables.reception.bars.push((Ok(7), bar)));
    let token = json!({"rememberToken": text(&first.body, "rememberToken")});
    assert_eq!(world.send(REMEMBER, &token).await.status, 403);
    world.change(|tables| {
        assert_eq!(tables.reception.holder(7).version, 1);
        assert!(
            tables
                .reception
                .families
                .values()
                .all(|(_, family)| family.is_over)
        );
    });
}

#[tokio::test]
async fn whoever_is_in_gets_something_to_ask_with_for_their_ticket_once() {
    let world = hotel().await;
    let _client = world.log_in(7).await;
    let ticket = json!({"ssoTicket": "a-ticket-for-7"});
    let done = world.send(EXCHANGE, &ticket).await;
    assert_eq!((done.status, text(&done.body, "username")), (200, "user-7"));
    let again = world.send(EXCHANGE, &ticket).await;
    assert_eq!(
        (again.status, text(&again.body, "error")),
        (401, "SSO ticket not recognised.")
    );
    let nothing = world.send(EXCHANGE, &json!({"ssoTicket": " "})).await;
    let error = text(&nothing.body, "error");
    assert_eq!(
        (nothing.status, error),
        (400, "Missing or invalid ssoTicket.")
    );

    let pass = format!(
        "Authorization: Bearer {}\r\n",
        text(&done.body, "accessToken")
    );
    assert_eq!(world.web("POST", RENEW, &pass, "").await.status, 200);
    assert_eq!(world.send(RENEW, &json!({})).await.status, 401);
}

#[tokio::test]
async fn a_ticket_is_known_while_whoever_has_it_is_being_let_in() {
    let world = hotel().await;
    world.change(|tables| {
        with(tables, 7, |_| {});
        tables.slow_to_let_in = Duration::from_millis(600);
    });
    let ticket = json!({"ssoTicket": "a-ticket-for-7"});
    let mut client = world.connect().await;
    client.offer("a-ticket-for-7").await;
    world.wait_for(|tables| tables.tickets.is_empty()).await;
    let done = world.send(EXCHANGE, &ticket).await;
    assert_eq!((done.status, text(&done.body, "username")), (200, "user-7"));
    // That was the one time.
    assert_eq!(world.send(EXCHANGE, &ticket).await.status, 401);
    client.until(2491).await;

    // Whoever is not let in has no ticket either.
    world.change(|tables| {
        with(tables, 8, |_| {});
        let ban = Ban {
            user: Some(8),
            reason: String::new(),
            until: i64::MAX,
        };
        tables.bans.insert(8, ban);
    });
    let mut client = world.connect().await;
    client.offer("a-ticket-for-8").await;
    world.wait_for(|tables| tables.tickets.is_empty()).await;
    let ticket = json!({"ssoTicket": "a-ticket-for-8"});
    assert_eq!(world.send(EXCHANGE, &ticket).await.status, 401);
}

#[tokio::test]
async fn a_ticket_on_several_lines_is_known_if_one_of_them_gets_in() {
    let ticket = json!({"ssoTicket": "a-ticket-for-7"});
    // Which of the lines is looked at first is by chance.
    for _ in 0..4 {
        let world = hotel().await;
        world.change(|tables| {
            with(tables, 7, |_| {});
            tables.slow_to_let_in = Duration::from_millis(900);
            tables.slow_to_refuse = Duration::from_millis(300);
        });
        let mut first = world.connect().await;
        first.offer("a-ticket-for-7").await;
        world.wait_for(|tables| tables.tickets.is_empty()).await;
        let mut others = Vec::new();
        for _ in 0..3 {
            let mut other = world.connect().await;
            other.offer("a-ticket-for-7").await;
            others.push(other);
        }
        // Long enough for the hotel to have heard of all of them.
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(world.send(EXCHANGE, &ticket).await.status, 200);
        first.until(2491).await;
    }
}

#[tokio::test]
async fn only_somebody_who_is_in_can_go_on_asking() {
    let world = hotel().await;
    let done = world.send(LOGIN, &credentials()).await;
    let pass = format!(
        "Authorization: bearer {}\r\n",
        text(&done.body, "accessToken")
    );
    let refused = world.web("POST", RENEW, &pass, "").await;
    let error = text(&refused.body, "error");
    assert_eq!(
        (refused.status, error),
        (401, "Access token cannot be renewed.")
    );
}

#[tokio::test]
async fn somebody_who_logs_out_is_shown_out_and_nothing_they_had_is_good() {
    let world = hotel().await;
    let first = remembered(&world, true).await;
    let mut client = world.log_in(7).await;
    let cookie = first
        .header("Set-Cookie")
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let pass = text(&first.body, "accessToken");
    let headers = format!("Cookie: {cookie}\r\nAuthorization: Bearer {pass}\r\n");
    let out = world.web("POST", LOGOUT, &headers, "").await;
    assert_eq!(
        (out.status, text(&out.body, "message")),
        (200, "Logged out.")
    );
    assert!(
        out.header("Set-Cookie")
            .starts_with("octane_remember=; Max-Age=0; ")
    );
    let (told, _): (Vec<u16>, _) = client.farewell().await;
    assert_eq!(told.last(), Some(&4000));
    assert_eq!(world.web("POST", REFRESH, &headers, "").await.status, 401);
    let _again = world.log_in(7).await;
    assert_eq!(world.web("POST", RENEW, &headers, "").await.status, 401);
    // Nobody at all may log out as well.
    let out = world.send(LOGOUT, &json!({})).await;
    assert_eq!((out.status, out.header("Set-Cookie")), (200, ""));
}

#[tokio::test]
async fn a_ticket_that_was_put_back_is_not_good_once_the_hotel_has_closed() {
    let mut house = house_with(&[]);
    house.returning.waits_for = 30;
    let world = World::open(house, |_| {}).await;
    drop(world.log_in(7).await);
    let is_back = |tables: &crate::memory::Tables| tables.tickets.contains_key("a-ticket-for-7");
    world.wait_for(is_back).await;
    let store = world.close().await;
    assert!(!is_back(&store.tables.lock().unwrap()));
}

#[tokio::test]
async fn a_page_asks_whether_a_name_is_free() {
    let world = hotel().await;
    let name = |name: &str| json!({ "username": name });
    let free = world
        .send("/api/auth/check-username", &name("user-8"))
        .await;
    assert_eq!((free.status, free.body), (200, json!({"available": true})));
    let taken = world
        .send("/api/auth/check-username", &name(" user-7 "))
        .await;
    let not_free = json!({"available": false, "error": "This Habbo name is already taken."});
    assert_eq!(taken.body, not_free);
    let wrong = world.send("/api/auth/check-username", &name("a b")).await;
    let error = text(&wrong.body, "error");
    assert_eq!(
        (wrong.status, error),
        (
            400,
            "Username must be 3-32 chars (letters, numbers, . _ -)."
        )
    );
    let mail = json!({"email": "user-7@example.com"});
    let taken = world.send("/api/auth/check-email", &mail).await;
    let not_free = json!({"available": false, "error": "This email is already in use."});
    assert_eq!(taken.body, not_free);
    for _ in 4..20 {
        assert_eq!(world.send("/api/auth/check-email", &mail).await.status, 200);
    }
    let waits = world.send("/api/auth/check-email", &mail).await;
    assert_eq!(waits.status, 429);
    assert!(text(&waits.body, "error").starts_with("Too many requests. Try again in "));
}

fn newcomer(name: &str, mail: &str) -> Value {
    json!({
        "username": name, "email": mail, "password": "long enough", "figure": "hd-1-2.ch-3",
        "gender": "f", "templateId": "3",
    })
}

#[tokio::test]
async fn somebody_makes_an_account_and_logs_in_with_it() {
    let world = hotel_with(&[("register.max_per_ip", "1")]).await;
    let refusals = [
        (
            newcomer("a b", "a@b.c"),
            400,
            "Username must be 3-32 chars (letters, numbers, . _ -).",
        ),
        (newcomer("Ada", "a@b"), 400, "Invalid email address."),
        (
            newcomer("admin", "a@b.c"),
            409,
            "That username is not allowed.",
        ),
        (
            newcomer("user-7", "a@b.c"),
            409,
            "That Habbo name is already in use.",
        ),
        (
            newcomer("Ada", "user-7@example.com"),
            409,
            "That email address is already in use.",
        ),
        (
            newcomer("user-7", "user-7@example.com"),
            409,
            "That Habbo name and email are already in use.",
        ),
    ];
    for (form, status, error) in refusals {
        let refused = world.send(REGISTER, &form).await;
        assert_eq!(
            (refused.status, text(&refused.body, "error")),
            (status, error)
        );
    }
    let mut short = newcomer("Ada", "a@b.c");
    short["password"] = json!("short");
    let refused = world.send(REGISTER, &short).await;
    assert_eq!(
        text(&refused.body, "error"),
        "Password must be at least 8 characters."
    );
    let mut long = newcomer("Ada", "a@b.c");
    long["password"] = json!("8".repeat(73));
    let far = newcomer("Ada", &format!("{}@b.c", "a".repeat(251)));
    for (form, error) in [
        (long, "Password too long."),
        (far, "Invalid email address."),
    ] {
        let refused = world.send(REGISTER, &form).await;
        let told = (refused.status, text(&refused.body, "error"));
        assert_eq!(told, (400, error));
    }

    let made = world.send(REGISTER, &newcomer("Ada", "a@b.c")).await;
    assert_eq!(made.status, 200, "{}", made.body);
    assert_eq!(
        text(&made.body, "message"),
        "Welcome aboard, Ada! Your account is ready — log in below with the password you just chose."
    );
    let ada = world.change(|tables| tables.reception.newcomers[0].clone());
    assert_eq!(
        (&*ada.look, &*ada.gender, ada.template),
        ("hd-1-2.ch-3", "F", 3)
    );
    assert_eq!(ada.address, "203.0.113.7");
    assert!(ada.password.0.starts_with("$2a$12$"));
    let login = json!({"username": "Ada", "password": "long enough"});
    assert_eq!(world.send(LOGIN, &login).await.status, 200);

    let full = world.send(REGISTER, &newcomer("Bob", "b@b.c")).await;
    let error = "This IP has reached the maximum of 1 registered accounts.";
    assert_eq!((full.status, text(&full.body, "error")), (429, error));
}

#[tokio::test]
async fn a_hotel_may_take_nobody_new() {
    let world = hotel_with(&[("login.register.enabled", "0")]).await;
    let closed = world.send(REGISTER, &newcomer("Ada", "a@b.c")).await;
    assert_eq!(
        (closed.status, text(&closed.body, "error")),
        (403, "Registration is closed.")
    );
}

#[tokio::test]
async fn a_page_shows_the_news_and_the_rooms_to_begin_with() {
    let world = hotel().await;
    world.change(|tables| {
        tables.reception.templates = vec![Template {
            id: 3,
            title: "Loft".to_owned(),
            description: "High up".to_owned(),
            thumbnail: "loft.png".to_owned(),
        }];
        tables.reception.news = vec![Story {
            id: 1,
            title: "New".to_owned(),
            body: "All of it".to_owned(),
            image: Some("x".repeat(512 * 1024 + 1)),
            link_text: "Look".to_owned(),
            link_url: "/there".to_owned(),
        }];
    });
    let rooms = world.look_at("/api/auth/room-templates").await;
    let loft = json!({
        "templateId": 3, "title": "Loft", "description": "High up", "thumbnail": "loft.png",
    });
    assert_eq!(rooms.body, json!({ "templates": [loft] }));
    let story = json!({
        "id": 1, "title": "New", "body": "All of it", "image": null, "linkText": "Look",
        "linkUrl": "/there",
    });
    for _ in 0..2 {
        let news = world.look_at("/api/auth/news").await;
        assert_eq!(news.body, json!({ "news": [story] }));
        assert_eq!(news.header("Cache-Control"), "public, max-age=30");
    }
    assert_eq!(world.change(|tables| tables.reception.reads), 1);
}

#[tokio::test]
async fn a_page_is_told_when_something_is_wrong_here() {
    let world = hotel().await;
    world.change(|tables| tables.reception.is_broken = true);
    let failed = world.send(LOGIN, &credentials()).await;
    assert_eq!(
        (failed.status, text(&failed.body, "error")),
        (500, "Server error.")
    );
    // There is nothing a page could do about this one.
    assert_eq!(world.send(LOGOUT, &json!({})).await.status, 200);
}

#[tokio::test]
async fn a_secret_that_is_made_up_is_written_down() {
    let world = hotel_with(&[("login.remember.jwt.secret", "a secret of ours")]).await;
    remembered(&world, false).await;
    remembered(&world, false).await;
    let written = world.change(|tables| tables.watch_book.clone());
    let secrets: Vec<&String> = written
        .iter()
        .filter(|line| line.contains("secret"))
        .collect();
    let [secret] = &secrets[..] else {
        panic!("{secrets:?}");
    };
    let secret = secret.strip_prefix("login.access.jwt.secret=").unwrap();
    assert_eq!(secret.len(), 64);
}

#[tokio::test]
async fn a_page_from_elsewhere_cannot_read_what_is_said() {
    let mut house = World::house();
    house.origins = Origins::parse("192.168.0.9");
    let world = World::open_to_its_own(house, |_| {}).await;
    let ours = "Origin: http://192.168.0.9:4173\r\n";
    let read = world.web("GET", "/api/health", ours, "").await;
    assert_eq!(
        read.header("Access-Control-Allow-Origin"),
        "http://192.168.0.9:4173"
    );
    let theirs = "Origin: http://evil.example\r\n";
    let read = world.web("GET", "/api/health", theirs, "").await;
    assert_eq!(read.header("Access-Control-Allow-Origin"), "");
}

#[tokio::test]
async fn somebody_logs_in_when_turnstile_says_they_are_no_robot() {
    let turnstile = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = turnstile.local_addr().unwrap();
    let settings = [
        ("login.turnstile.enabled", "1"),
        ("login.turnstile.secretkey", "the secret"),
    ];
    let world = robots_out(&settings, format!("http://{at}/siteverify")).await;
    let asked = tokio::spawn(async move {
        let mut asked = Vec::new();
        for is_let_through in [true, false] {
            let (mut stream, _) = turnstile.accept().await.unwrap();
            let mut question = Vec::new();
            while !question.ends_with(b"remoteip=203.0.113.7") {
                let read = stream.read_buf(&mut question).await.unwrap();
                assert_ne!(read, 0, "{}", String::from_utf8_lossy(&question));
            }
            let said = json!({"success": is_let_through}).to_string();
            let length = said.len();
            let said = format!("HTTP/1.1 200 OK\r\nContent-Length: {length}\r\n\r\n{said}");
            stream.write_all(said.as_bytes()).await.unwrap();
            asked.push(String::from_utf8(question).unwrap());
        }
        asked
    });

    let mut form = credentials();
    form["turnstileToken"] = "a token".into();
    assert_eq!(world.send(LOGIN, &form).await.status, 200);
    let refused = world.send(LOGIN, &form).await;
    assert_eq!(
        (refused.status, text(&refused.body, "error")),
        (403, "Security check failed.")
    );
    for question in asked.await.unwrap() {
        assert!(question.starts_with("POST /siteverify "), "{question}");
        let said = "secret=the+secret&response=a+token&remoteip=203.0.113.7";
        assert!(question.ends_with(said), "{question}");
    }
}

#[tokio::test]
async fn nobody_logs_in_when_turnstile_cannot_be_asked() {
    // Nothing listens on the first port.
    let nowhere = "http://127.0.0.1:1/".to_owned();
    let is_on = ("login.turnstile.enabled", "1");
    let mut form = credentials();
    let world = robots_out(
        &[is_on, ("login.turnstile.secretkey", "x")],
        nowhere.clone(),
    )
    .await;
    assert_eq!(world.send(LOGIN, &form).await.status, 403);
    form["turnstileToken"] = "a token".into();
    assert_eq!(world.send(LOGIN, &form).await.status, 403);
    let world = robots_out(&[is_on], nowhere).await;
    assert_eq!(world.send(LOGIN, &form).await.status, 403);
}

/// A hotel that asks Turnstile here.
async fn robots_out(settings: &[(&str, &str)], address: String) -> World {
    let mut house = house_with(settings);
    house.reception.turnstile.address = address;
    World::open(house, |tables| tables.reception.enrol(7, "secret-7")).await
}

#[tokio::test]
async fn nobody_starts_out_in_what_is_sold() {
    let figures = crate::looks::data_of_figures("newcomers");
    let mut house = house_with(&[("register.default.look", "hd-9-9")]);
    house.looks.figures.clone_from(&figures);
    let world = World::open(house, |_| ()).await;
    for (name, figure, look) in [
        ("Ada", "hd-1-2.ch-30", "hd-1-2.ch-30"),
        ("Bea", "hd-1-2.ch-32", "hd-9-9"),
    ] {
        let mut form = newcomer(name, &format!("{name}@example.com"));
        form["figure"] = json!(figure);
        let made = world.send(REGISTER, &form).await;
        assert_eq!(made.status, 200, "{:?}", made.body);
        let made = world.change(|tables| tables.reception.newcomers.pop());
        assert_eq!(made.unwrap().look, look, "{name}");
    }
    std::fs::remove_file(figures).unwrap();
}
