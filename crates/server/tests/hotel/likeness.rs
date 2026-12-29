//! Pictures that people put on their profiles, over HTTP and over a connection.

use std::time::Duration;

use polaris_server::House;
use polaris_server::profile::{Gallery, Part, Reserve};
use serde_json::json;

use crate::camera::Folder;
use crate::memory::Tables;
use crate::people::{grant, rooms, talk, told, with};
use crate::reception::text;
use crate::world::{Client, WebAnswer, World};

const UPLOAD: &str = "/profile-images/upload?kind=banner";
const LIBRARY: &str = "/profile-images/library?kind=banner";
const STYLE: &str = "/profile-images/style?value=";

/// A picture of this size, all of one colour.
fn picture(width: u32, height: u32) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    let points = [200, 30, 30].repeat((width * height).try_into().unwrap());
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&points).unwrap();
    writer.finish().unwrap();
    file
}

fn banner() -> Vec<u8> {
    picture(1280, 220)
}

fn moving() -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = gif::Encoder::new(&mut file, 2, 1, &[255, 0, 0, 0, 0, 255]).unwrap();
    for points in [[0, 1], [1, 0]] {
        let frame = gif::Frame::from_indexed_pixels(2, 1, points.as_slice(), None);
        encoder.write_frame(&frame).unwrap();
    }
    drop(encoder);
    file
}

fn house(folder: &Folder, pause: u64) -> House {
    let mut house = World::house();
    house.album.folder.clone_from(&folder.0);
    house.album.pause = Duration::from_secs(pause);
    house
}

async fn hotel(house: House, fill: impl FnOnce(&mut Tables)) -> (World, Client, String) {
    let world = World::open(house, |tables| {
        fill(tables);
        tables.reception.enrol(7, "secret-7");
    })
    .await;
    let client = world.log_in(7).await;
    let ticket = json!({"ssoTicket": "a-ticket-for-7"});
    let let_in = world.send("/api/auth/sso-token", &ticket).await;
    let pass = text(&let_in.body, "accessToken").to_owned();
    (world, client, pass)
}

async fn ask(world: &World, pass: &str, (method, path): (&str, &str), body: &[u8]) -> WebAnswer {
    let head = format!("Authorization: Bearer {pass}\r\n");
    world.web(method, path, &head, body).await
}

fn outcome(answer: &WebAnswer) -> (u16, &str) {
    let code = text(&answer.body, "code");
    assert_eq!(answer.body["ok"], code == "ok");
    (answer.status, code)
}

fn files(folder: &Folder) -> usize {
    std::fs::read_dir(&folder.0).map_or(0, Iterator::count)
}

/// The numbers of what somebody has, the newest first.
fn numbers(library: &WebAnswer) -> Vec<i64> {
    let items = library.body["items"].as_array().unwrap();
    items
        .iter()
        .map(|item| item["id"].as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn somebody_puts_up_pictures_and_shows_an_old_one_again() {
    let folder = Folder::new("likeness");
    let (world, _client, pass) = hotel(house(&folder, 0), |_| ()).await;
    let anybody = world.web("POST", UPLOAD, "", banner()).await;
    assert_eq!(outcome(&anybody), (401, "unauthorized"));

    let put_up = ask(&world, &pass, ("POST", UPLOAD), &banner()).await;
    assert_eq!(outcome(&put_up), (200, "ok"));
    let first = text(&put_up.body, "file").to_owned();
    assert!(first.starts_with("7_banner_"), "{first}");
    let seen = world.look_at(&format!("/profile-images/{first}")).await;
    assert_eq!(seen.status, 200);
    assert!(
        seen.head.contains("Content-Type: image/jpeg"),
        "{}",
        seen.head
    );
    let gone = world
        .look_at("/profile-images/7_banner_0123456789abcdef.jpg")
        .await;
    assert_eq!(gone.status, 404);
    let elsewhere = world.look_at("/profile-images/../config.ini").await;
    assert_eq!(elsewhere.status, 404);

    let placed = format!("{UPLOAD}&scale=640&cx=640&cy=110&pixelated=1");
    let put_up = ask(&world, &pass, ("POST", &placed), &moving()).await;
    assert_eq!(outcome(&put_up), (200, "ok"));
    let second = text(&put_up.body, "file").to_owned();
    let seen = world.look_at(&format!("/profile-images/{second}")).await;
    assert!(
        seen.head.contains("Content-Type: image/gif"),
        "{}",
        seen.head
    );

    let library = ask(&world, &pass, ("GET", LIBRARY), b"").await;
    assert_eq!(numbers(&library), [2, 1]);
    let select = "/profile-images/select?kind=banner&id=";
    let again = ask(&world, &pass, ("POST", &format!("{select}1")), b"").await;
    assert_eq!(outcome(&again), (200, "ok"));
    assert_eq!(
        world.change(|tables| tables.wall.shown[&7].files[0].clone()),
        first
    );
    let hasty = ask(&world, &pass, ("POST", &format!("{select}2")), b"").await;
    assert_eq!(outcome(&hasty), (429, "rate_limited"));

    tokio::time::sleep(Duration::from_millis(1100)).await;
    let gone = ask(&world, &pass, ("DELETE", &format!("{LIBRARY}&id=1")), b"").await;
    assert_eq!(outcome(&gone), (200, "ok"));
    assert_eq!(
        world.change(|tables| tables.wall.shown[&7].files[0].clone()),
        ""
    );
    assert_eq!(files(&folder), 1);
    for _ in 0..7 {
        let put_up = ask(&world, &pass, ("POST", UPLOAD), &banner()).await;
        assert_eq!(outcome(&put_up), (200, "ok"));
    }
    assert_eq!(files(&folder), 6);
    let down = ask(&world, &pass, ("DELETE", UPLOAD), b"").await;
    assert_eq!(outcome(&down), (200, "ok"));
    assert_eq!(files(&folder), 6);
}

#[tokio::test]
async fn a_picture_that_is_not_right_is_not_put_up() {
    let folder = Folder::new("unlike");
    let (world, _client, pass) = hotel(house(&folder, 0), |_| ()).await;
    let background = "/profile-images/upload?kind=background";
    for (path, picture, outcome_) in [
        (
            "/profile-images/upload?kind=card",
            banner(),
            (400, "invalid"),
        ),
        (UPLOAD, picture(1280, 221), (400, "invalid")),
        (background, banner(), (400, "invalid")),
        (background, moving(), (400, "invalid")),
        (UPLOAD, moving(), (400, "invalid")),
        (UPLOAD, vec![0; 460_801], (413, "too_large")),
    ] {
        let put_up = ask(&world, &pass, ("POST", path), &picture).await;
        assert_eq!(outcome(&put_up), outcome_, "{path}");
    }
    let wrong = ask(&world, &pass, ("GET", UPLOAD), b"").await;
    assert_eq!(outcome(&wrong), (405, "invalid"));
    assert_eq!(files(&folder), 0);

    let (world, _client, pass) = hotel(house(&folder, 60), |_| ()).await;
    let wrong = ask(&world, &pass, ("POST", UPLOAD), b"no picture").await;
    assert_eq!(outcome(&wrong), (400, "invalid"));
    // One that was not right counts as well.
    let soon = ask(&world, &pass, ("POST", UPLOAD), &banner()).await;
    assert_eq!(outcome(&soon), (429, "rate_limited"));
    world.change(|tables| tables.wall.shown.entry(7).or_default().is_barred = true);
    let barred = ask(&world, &pass, ("POST", UPLOAD), &banner()).await;
    assert_eq!(outcome(&barred), (403, "blocked"));

    let mut closed = house(&folder, 0);
    closed.profiles.has_pictures = false;
    let (world, _client, pass) = hotel(closed, |_| ()).await;
    let closed = ask(&world, &pass, ("POST", UPLOAD), &banner()).await;
    assert_eq!(outcome(&closed), (403, "disabled"));
}

#[tokio::test]
async fn somebody_mixes_a_background_of_what_they_may_pick() {
    let folder = Folder::new("mixture");
    let (world, client, pass) = hotel(house(&folder, 0), |tables| {
        let club = Reserve {
            is_for_club: true,
            ..Reserve::default()
        };
        let parts = [(3, Reserve::default()), (4, club)];
        let parts = parts.map(|(number, reserve)| ((Part::Card, number), reserve));
        tables.gallery = Gallery::new(parts);
    })
    .await;
    let options = ask(&world, &pass, ("GET", "/profile-images/options"), b"").await;
    assert_eq!(
        options.body["categories"]["card"],
        json!({"3": "", "4": "hc"})
    );
    assert_eq!(options.body["categories"]["banner"], json!({}));
    assert_eq!(
        (&options.body["enforced"], &options.body["features"]),
        (&json!(true), &json!(7))
    );

    for (value, outcome_) in [
        ("AABBCC%3B001122%3B45%3B4", (403, "locked")),
        ("AABBCC%3B001122%3B46%3B3", (400, "invalid")),
        ("AABBCC%3B001122%3B45%3B3", (200, "ok")),
        ("", (429, "rate_limited")),
    ] {
        let mixed = ask(&world, &pass, ("POST", &format!("{STYLE}{value}")), b"").await;
        assert_eq!(outcome(&mixed), outcome_, "{value}");
    }
    let kept = world.change(|tables| tables.wall.mixtures[&7].clone());
    assert_eq!(kept, "aabbcc;001122;45;3");

    drop(client);
    for _ in 0..100 {
        let options = ask(&world, &pass, ("GET", "/profile-images/options"), b"").await;
        if options.body["categories"]["card"] == json!({"3": "offline", "4": "offline"}) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("they are still there");
}

#[tokio::test]
async fn staff_take_pictures_and_have_somebody_put_up_no_more() {
    let folder = Folder::new("staff");
    let (world, _client, pass) = hotel(house(&folder, 0), |tables| {
        rooms(tables);
        with(tables, 1, |account| {
            account.rank.id = 7;
            grant(account, "cmd_profileimage");
        });
    })
    .await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    let put_up = ask(&world, &pass, ("POST", UPLOAD), &banner()).await;
    assert_eq!(outcome(&put_up), (200, "ok"));
    for (line, answer) in [
        (
            ":profileimage user-7",
            "Use :profileimage <username> <remove|block|unblock>",
        ),
        (
            ":profileimage nobody remove",
            "There is no user called nobody.",
        ),
        (
            ":profilepicture user-7 BLOCK",
            "The profile pictures of user-7 were removed and they can no longer upload.",
        ),
    ] {
        talk(&mut one, line).await;
        told(&mut one, answer).await;
    }
    assert_eq!(files(&folder), 0);
    let gone = world.change(|tables| tables.wall.gone.clone());
    assert_eq!(gone, [(text(&put_up.body, "file").to_owned(), 1)]);
    let barred = ask(&world, &pass, ("POST", UPLOAD), &banner()).await;
    assert_eq!(outcome(&barred), (403, "blocked"));
    talk(&mut one, ":profileimage user-7 unblock").await;
    told(&mut one, "user-7 can upload profile pictures again.").await;
    let put_up = ask(&world, &pass, ("POST", UPLOAD), &banner()).await;
    assert_eq!(outcome(&put_up), (200, "ok"));
}

#[tokio::test]
async fn a_file_that_nobody_has_goes_when_it_is_old() {
    let folder = Folder::new("orphans");
    std::fs::create_dir_all(&folder.0).unwrap();
    let old = std::time::SystemTime::now() - Duration::from_secs(3600);
    let put = |name: &str, is_old: bool| {
        let file = std::fs::File::create(folder.0.join(name)).unwrap();
        if is_old {
            file.set_modified(old).unwrap();
        }
    };
    put("7_banner_0123456789abcdef.jpg", true);
    put("7_banner_0123456789abcdee.jpg", false);
    put("something-else.jpg", true);
    let world = World::open(house(&folder, 0), |_| ()).await;
    world.wait_for(|tables| tables.wall.gone.len() == 1).await;
    assert_eq!(files(&folder), 2);
}
