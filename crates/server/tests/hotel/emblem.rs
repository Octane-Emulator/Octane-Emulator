//! Badges that people draw in the client, over HTTP and over a connection.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use octane_server::emblem::Terms;
use serde_json::{Value, json};

use crate::camera::Folder;
use crate::memory::Tables;
use crate::reception::{house_with, text};
use crate::world::{Client, WebAnswer, World};

const CUSTOM: &str = "/api/badges/custom";
const BOARD: &str = "/api/badges/leaderboard";
const ALL: u16 = 717;
const CREDITS: u16 = 3475;

fn drawing(side: u32, colour: [u8; 4]) -> String {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, side, side);
    encoder.set_color(png::ColorType::Rgba);
    let points = colour.repeat(usize::try_from(side * side).unwrap());
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&points).unwrap();
    writer.finish().unwrap();
    format!("data:image/png;base64,{}", STANDARD.encode(file))
}

fn badge(name: &str, colour: [u8; 4]) -> Value {
    json!({"name": name, "description": "Mine\n", "image": drawing(40, colour)})
}

async fn hotel(folder: &Folder, price: i32) -> (World, Client, String) {
    let folder = folder.0.to_string_lossy().into_owned();
    let world = World::open(house_with(&[]), move |tables| {
        tables.emblem_terms = Some(Terms {
            folder,
            address: "/badges".to_owned(),
            price,
            currency: -1,
        });
        tables.reception.enrol(7, "secret-7");
        tables.money.insert((7, -1), 25);
    })
    .await;
    let client = world.log_in(7).await;
    let ticket = json!({"ssoTicket": "a-ticket-for-7"});
    let let_in = world.send("/api/auth/sso-token", &ticket).await;
    let pass = text(&let_in.body, "accessToken").to_owned();
    (world, client, pass)
}

async fn ask(world: &World, pass: &str, (method, path): (&str, &str), body: &Value) -> WebAnswer {
    let head = format!("Authorization: Bearer {pass}\r\n");
    let body = body.to_string();
    let body = if method == "GET" { "" } else { &body };
    world.web(method, path, &head, body).await
}

fn refused(answer: &WebAnswer) -> (u16, &str) {
    (answer.status, text(&answer.body, "code"))
}

fn codes(tables: &Tables) -> Vec<String> {
    let own = tables.badges.iter().filter(|(user, _)| *user == 7);
    own.map(|(_, code)| code.clone()).collect()
}

#[tokio::test]
async fn somebody_draws_a_badge_draws_it_anew_and_throws_it_away() {
    let folder = Folder::new("emblems");
    let (world, mut client, pass) = hotel(&folder, 0).await;
    let anybody = world.look_at(CUSTOM).await;
    assert_eq!(anybody.status, 401);

    let red = badge("  Rood\t", [255, 0, 0, 255]);
    let made = ask(&world, &pass, ("POST", CUSTOM), &red).await;
    assert_eq!((made.status, text(&made.body, "name")), (201, "Rood"));
    let code = text(&made.body, "badgeId").to_owned();
    assert_eq!(text(&made.body, "description"), "Mine");
    assert_eq!(text(&made.body, "url"), format!("/badges/{code}.gif"));
    client.until(ALL).await;
    let file = std::fs::read(folder.0.join(format!("{code}.gif"))).unwrap();
    assert!(file.starts_with(b"GIF89a"));

    let own = ask(&world, &pass, ("GET", CUSTOM), &json!({})).await;
    assert_eq!(own.body["badges"], json!([made.body]));
    assert_eq!(own.body["max"], 5);
    let texts = world.look_at("/api/badges/custom/texts").await;
    assert_eq!(texts.body["texts"][format!("badge_name_{code}")], "Rood");
    assert!(texts.head.contains("max-age=30"), "{}", texts.head);

    let blue = badge("Blauw", [0, 0, 255, 255]);
    let one = format!("{CUSTOM}/{code}");
    let anew = ask(&world, &pass, ("PUT", &one), &blue).await;
    assert_eq!((anew.status, text(&anew.body, "name")), (200, "Blauw"));
    let new = text(&anew.body, "badgeId").to_owned();
    client.until(ALL).await;
    world.change(|tables| assert_eq!(codes(tables).concat(), new));
    assert!(!folder.0.join(format!("{code}.gif")).exists());
    let gone = ask(&world, &pass, ("DELETE", &one), &json!({})).await;
    assert_eq!(refused(&gone), (404, "not_found"));

    let one = format!("{CUSTOM}/{new}");
    let gone = ask(&world, &pass, ("DELETE", &one), &json!({})).await;
    assert_eq!((gone.status, text(&gone.body, "deleted")), (200, &*new));
    client.until(ALL).await;
    let texts = world.look_at("/api/badges/custom/texts").await;
    assert_eq!(
        (&texts.body["count"], &texts.body["version"]),
        (&json!(0), &json!(3))
    );

    let again = ask(&world, &pass, ("DELETE", &one), &json!({})).await;
    assert_eq!(again.status, 404);
    let again = ask(&world, &pass, ("DELETE", &one), &json!({})).await;
    assert_eq!(refused(&again), (429, "rate_limited"));
}

#[tokio::test]
async fn whoever_draws_one_anew_twice_at_once_keeps_it() {
    let folder = Folder::new("emblems-at-once");
    let (world, _client, pass) = hotel(&folder, 0).await;
    let red = badge("Rood", [255, 0, 0, 255]);
    let made = ask(&world, &pass, ("POST", CUSTOM), &red).await;
    let one = format!("{CUSTOM}/{}", text(&made.body, "badgeId"));

    let (first, second) = tokio::join!(
        ask(&world, &pass, ("PUT", &one), &red),
        ask(&world, &pass, ("PUT", &one), &red)
    );
    let mut answers = [first.status, second.status];
    answers.sort_unstable();
    assert_eq!(answers, [200, 404], "the other one is gone by then");
    world.change(|tables| {
        let drawn: Vec<String> = tables.emblems.iter().map(|one| one.code.clone()).collect();
        assert_eq!(codes(tables), drawn);
    });
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1);
}

#[tokio::test]
async fn a_badge_costs_what_it_costs() {
    let folder = Folder::new("paid-emblems");
    let (world, mut client, pass) = hotel(&folder, 15).await;
    let small = json!({"image": drawing(39, [0; 4])});
    let answer = ask(&world, &pass, ("POST", CUSTOM), &small).await;
    assert_eq!(refused(&answer), (400, "wrong_dimensions"));

    let red = badge("Rood", [255, 0, 0, 255]);
    let made = ask(&world, &pass, ("POST", CUSTOM), &red).await;
    assert_eq!(made.status, 201);
    client.until(CREDITS).await;
    let poor = ask(&world, &pass, ("POST", CUSTOM), &red).await;
    assert_eq!(refused(&poor), (402, "insufficient_funds"));
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 1);

    drop(client);
    // The hotel does not notice at once that somebody has left.
    for _ in 0..3 {
        let away = ask(&world, &pass, ("POST", CUSTOM), &red).await;
        match refused(&away) {
            (409, "must_be_online") | (429, "rate_limited") => return,
            other => assert_eq!(other, (402, "insufficient_funds")),
        }
    }
}

#[tokio::test]
async fn whoever_has_the_most_badges_is_first() {
    let world = World::with(|tables| {
        tables.reception.enrol(7, "secret-7");
        let badges = [(7, "A"), (7, "B"), (8, "B"), (8, "C"), (8, "D")];
        tables.badges = badges.map(|(user, code)| (user, code.to_owned())).into();
    })
    .await;
    let _client = world.log_in(7).await;
    let let_in = json!({"ssoTicket": "a-ticket-for-7"});
    let let_in = world.send("/api/auth/sso-token", &let_in).await;
    let pass = text(&let_in.body, "accessToken").to_owned();

    let all = ask(&world, &pass, ("GET", BOARD), &json!({})).await;
    assert_eq!((all.status, &all.body["viewerUserId"]), (200, &json!(7)));
    let badges = &all.body["leaderboards"]["totalBadges"];
    assert_eq!(badges["entries"][0]["userId"], 8);
    assert_eq!(badges["viewerEntry"]["rank"], 2);
    let common = &all.body["leaderboards"]["rarity"]["common"];
    assert_eq!(
        (&common["totalPlayers"], &common["viewerEntry"]["rank"]),
        (&json!(0), &json!(0))
    );
    assert_eq!(all.body["thresholds"]["epicMinOwners"], 7);

    let anybody = world.look_at(BOARD).await;
    let own = &anybody.body["leaderboards"]["totalBadges"]["viewerEntry"];
    assert_eq!(*own, json!({}));
    let second = world
        .look_at("/api/badges/leaderboard?board=unique&offset=1")
        .await;
    assert_eq!(second.body["entries"][0]["userId"], 7);
    assert_eq!(second.body["rankedPlayers"], 2);
    let unknown = world.look_at("/api/badges/leaderboard?board=x").await;
    assert_eq!(
        (unknown.status, text(&unknown.body, "error")),
        (400, "Unknown board.")
    );
    assert_eq!(world.send(BOARD, &json!({})).await.status, 405);
}
