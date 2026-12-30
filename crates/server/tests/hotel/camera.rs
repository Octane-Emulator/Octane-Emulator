//! Taking photos over a connection, and what people do with them.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use octane_game::furniture::{Kind, Mount};
use octane_photo::{Limits, Places, seal};
use octane_protocol::PacketReader;
use octane_server::account::Account;
use octane_server::camera::Mode;
use octane_server::camera::darkroom::DarkroomCare;
use octane_server::camera::fetch::FetchCare;
use octane_server::camera::picture::Picture;
use octane_server::house::House;
use octane_server::purse::{Currency, Purse};
use octane_server::sample;
use serde_json::json;

use crate::memory::Tables;
use crate::people::{grant, rooms, with};
use crate::world::{Client, World};

const ENTERED: u16 = 133;
const PUBLISHED: u16 = 2057;
const NEW_ITEMS: u16 = 2103;
const BOUGHT: u16 = 2783;
const SAVED: u16 = 3595;
const PHOTO: u16 = 3696;
const ALERT: u16 = 3801;
const PRICES: u16 = 3878;
const NOT_BOUGHT: u16 = 10327;

const DIAMONDS: Currency = Currency::DIAMONDS;

/// A folder of a test's own, which is gone when the test is.
pub(crate) struct Folder(pub(crate) PathBuf);

impl Folder {
    pub(crate) fn new(name: &str) -> Self {
        let name = format!("octane-camera-{name}-{}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    fn files(&self) -> Vec<String> {
        let files = std::fs::read_dir(&self.0).into_iter().flatten();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<String> = names.collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// A hotel in which clients draw their photos.
fn studio(folder: &Folder) -> House {
    let mut house = World::house();
    let camera = &mut house.camera;
    camera.mode = Mode::Upload;
    camera.pause = 0;
    camera.article = 7;
    r#"{"t":%timestamp%, "u":"%id%", "w":"%url%"}"#.clone_into(&mut camera.data);
    "http://photos/".clone_into(&mut camera.address);
    let path = |path: &Path| path.to_str().unwrap().to_owned();
    camera.photos = path(&folder.0);
    camera.thumbnails = path(&folder.0);
    house
}

/// Lets somebody take photos, and gives them money for it.
fn equip(account: &mut Account) {
    grant(account, "acc_camera");
    account.purse = Purse::new([(Currency::CREDITS, 5), (DIAMONDS, 3)]);
}

/// User 1 may take photos, has 5 credits and 3 diamonds, and room 1.
fn photographer(tables: &mut Tables) {
    rooms(tables);
    let mut article = sample::article(7);
    let definition = Arc::make_mut(&mut article.definition);
    (definition.kind, definition.mount) = (Kind::named("external_image"), Mount::Wall);
    tables.catalogue.push(article);
    with(tables, 1, equip);
    tables.money.insert((1, -1), 5);
    tables.money.insert((1, DIAMONDS.get()), 3);
}

/// A white picture.
fn picture(width: u32, height: u32) -> Vec<u8> {
    let mut sent = Vec::new();
    let mut encoder = png::Encoder::new(&mut sent, width, height);
    encoder.set_color(png::ColorType::Grayscale);
    let mut writer = encoder.write_header().unwrap();
    let points = vec![255; (width * height).try_into().unwrap()];
    writer.write_image_data(&points).unwrap();
    writer.finish().unwrap();
    sent
}

async fn send(client: &mut Client, header: u16, sent: &[u8]) {
    client
        .say(header, |body| {
            body.write_i32(sent.len().try_into().unwrap());
            body.write_raw(sent);
        })
        .await;
}

fn text(body: &[u8]) -> String {
    PacketReader::new(body).read_string().unwrap().into_owned()
}

/// Takes a photo, and says what its file is called.
async fn snap(client: &mut Client) -> String {
    send(client, 3226, &picture(320, 320)).await;
    text(&client.until(PHOTO).await)
}

/// Takes one that does not come out, and says why not.
async fn fail(client: &mut Client, sent: &[u8]) -> String {
    send(client, 3226, sent).await;
    let why = text(&client.until(ALERT).await);
    assert_eq!(text(&client.until(PHOTO).await), "");
    why
}

async fn buy(client: &mut Client) {
    client
        .say(2408, |body| body.write_string("").unwrap())
        .await;
}

#[tokio::test]
async fn a_photo_is_taken_and_bought() {
    let folder = Folder::new("bought");
    let world = World::open(studio(&folder), photographer).await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    one.say(796, |_| {}).await;
    let prices = [2, 0, 1, 5, 5].map(i32::to_be_bytes).concat();
    assert_eq!(one.until(PRICES).await, prices);

    let file = snap(&mut one).await;
    let small = file.replace(".png", "_small.png");
    assert_eq!(folder.files(), [file.clone(), small.clone()]);
    let small = std::fs::read(folder.0.join(small)).unwrap();
    // How wide and how high it is stands behind the first sixteen bytes.
    assert_eq!(small[16..24], [0, 0, 0, 160, 0, 0, 0, 160]);

    buy(&mut one).await;
    one.until(BOUGHT).await;
    one.until(NEW_ITEMS).await;
    let data = world.change(|tables| {
        let photo = tables.furniture.values().next().unwrap();
        assert_eq!((photo.owner, photo.article), (1, 7));
        (photo.id, photo.state.clone())
    });
    let taken = file.trim_start_matches("1_").trim_end_matches(".png");
    let right = format!(
        r#"{{"t":{taken}, "u":"{}", "w":"http://photos/{file}","n":"user-1"}}"#,
        data.0
    );
    assert_eq!(data.1, right);
    world.keeps(|tables| tables.money[&(1, -1)], 3).await;
}

#[tokio::test]
async fn a_photo_is_only_for_where_it_was_taken() {
    let folder = Folder::new("elsewhere");
    let world = World::open(studio(&folder), photographer).await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    buy(&mut one).await;
    one.until(NOT_BOUGHT).await;

    snap(&mut one).await;
    one.go_to(2).await;
    tokio::time::sleep(Duration::from_millis(260)).await;
    buy(&mut one).await;
    let why = text(&one.until(ALERT).await);
    assert_eq!(
        why,
        "You can only buy a photo in the room where you took it."
    );
    one.until(NOT_BOUGHT).await;
    one.say(3959, |_| {}).await;
    assert_eq!(one.until(ENTERED).await, b"\0\0\x05error");
    one.say(2068, |_| {}).await;
    assert_eq!(one.until(PUBLISHED).await, [0, 0, 0, 0, 0]);
    world.keeps(|tables| tables.furniture.len(), 0).await;
}

#[tokio::test]
async fn a_photo_is_published_once_in_a_while() {
    let folder = Folder::new("published");
    let world = World::open(studio(&folder), photographer).await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    let file = snap(&mut one).await;
    one.say(2068, |_| {}).await;
    let told = one.until(PUBLISHED).await;
    let mut told = PacketReader::new(&told);
    assert!(told.read_bool().unwrap());
    assert_eq!(told.read_i32(), Ok(0));
    let address = format!("http://photos/{file}");
    assert_eq!(told.read_string().unwrap(), address);
    world.keeps(|tables| tables.money[&(1, 5)], 2).await;

    one.say(2068, |_| {}).await;
    let told = one.until(PUBLISHED).await;
    let mut told = PacketReader::new(&told);
    assert!(!told.read_bool().unwrap());
    assert!((170..=180).contains(&told.read_i32().unwrap()));
    assert_eq!(told.read_string().unwrap(), address);
    let shown = |tables: &Tables| {
        let shown = tables.published.iter();
        shown
            .map(|photo| (photo.user, photo.room, photo.address.clone()))
            .collect()
    };
    world.keeps(shown, vec![(1, 1, address)]).await;
}

#[tokio::test]
async fn coming_in_again_does_not_shorten_the_wait_to_publish() {
    let folder = Folder::new("again");
    let world = World::open(studio(&folder), photographer).await;
    let publish = async |one: &mut Client| {
        one.go_to(1).await;
        snap(one).await;
        one.say(2068, |_| {}).await;
        let told = one.until(PUBLISHED).await;
        let mut told = PacketReader::new(&told);
        (told.read_bool().unwrap(), told.read_i32().unwrap())
    };
    let mut one = world.let_in(1).await;
    assert_eq!(publish(&mut one).await, (true, 0));
    // Whoever only loses their line goes on with the same visit, so they have to be gone for good.
    let (status, _) = world.order("disconnect", json!({"user_id": 1})).await;
    assert_eq!(status, 0);
    world.change(|tables| with(tables, 1, equip));
    let mut one = world.let_in(1).await;
    let (is_shown, wait) = publish(&mut one).await;
    assert!(!is_shown);
    assert!((170..=180).contains(&wait), "{wait}");
    world.keeps(|tables| tables.published.len(), 1).await;
}

#[tokio::test]
async fn a_photo_is_entered_only_so_often() {
    let folder = Folder::new("entered");
    let mut house = studio(&folder);
    house.camera.entries = 1;
    let world = World::open(house, photographer).await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    snap(&mut one).await;
    one.say(3959, |_| {}).await;
    assert_eq!(one.until(ENTERED).await, [1, 0, 0]);
    tokio::time::sleep(Duration::from_millis(2020)).await;
    one.say(3959, |_| {}).await;
    assert_eq!(one.until(ENTERED).await, b"\0\0\x10too-many-submits");
    world.keeps(|tables| tables.entered.len(), 1).await;
}

#[tokio::test]
async fn what_is_no_photo_is_refused() {
    let folder = Folder::new("refused");
    let mut house = studio(&folder);
    house.camera.pause = 15;
    let world = World::open(house, |tables| {
        photographer(tables);
        with(tables, 2, |_| {});
    })
    .await;
    let mut two = world.let_in(2).await;
    two.go_to(1).await;
    let why = fail(&mut two, &picture(320, 320)).await;
    assert_eq!(why, "You don't have permission to use the camera!");

    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    let error = "Failed to create your picture. *sadpanda*";
    // What is for the hotel to draw does not count as a try, as it could not have known.
    assert_eq!(fail(&mut one, &[0x78, 0x9c, 1]).await, error);
    assert_eq!(fail(&mut one, b"nothing").await, error);
    assert_eq!(fail(&mut one, &picture(320, 319)).await, error);
    let why = fail(&mut one, &picture(320, 320)).await;
    assert!(why.starts_with("Please wait 1"), "{why}");
    assert_eq!(folder.files(), [""; 0]);
}

#[tokio::test]
async fn the_owner_takes_the_picture_of_a_room() {
    let folder = Folder::new("thumbnail");
    let world = World::open(studio(&folder), photographer).await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    send(&mut one, 1982, &picture(110, 90)).await;
    assert_eq!(one.until(SAVED).await, [1, 0]);
    assert_eq!(folder.files(), ["1.png"]);
    send(&mut one, 1982, &picture(641, 90)).await;
    one.until(ALERT).await;
    assert_eq!(one.until(SAVED).await, [0, 0]);
    one.go_to(2).await;
    send(&mut one, 1982, &picture(110, 90)).await;
    assert_eq!(one.until(SAVED).await, [0, 0]);
    assert_eq!(folder.files(), ["1.png"]);
}

#[tokio::test]
async fn nobody_takes_photos_where_a_switch_is_on() {
    let folder = Folder::new("switch");
    let world = World::open(studio(&folder), |tables| {
        photographer(tables);
        let mut switch = sample::article(8);
        Arc::make_mut(&mut switch.definition).kind = Kind::named("wf_conf_camera_disable");
        tables.catalogue.push(switch);
        let mut stored = sample::stored(80, 1);
        stored.article = 8;
        (stored.place.room, stored.place.x, stored.place.y) = (1, 2, 1);
        stored.state = "1".to_owned();
        tables.furniture.insert(80, stored);
    })
    .await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    let why = fail(&mut one, &picture(320, 320)).await;
    assert_eq!(why, "The camera is turned off in this room.");
}

/// A hotel that draws photos itself, with a white drawing of two by one points that is called `flag`.
fn darkroom(folder: &Folder) -> House {
    let mut house = studio(folder);
    let drawings = folder.0.join("drawings");
    std::fs::create_dir_all(&drawings).unwrap();
    std::fs::write(drawings.join("flag.png"), picture(2, 1)).unwrap();
    house.camera.mode = Mode::Server;
    house.camera.darkroom = DarkroomCare {
        workers: 1,
        queue: 1,
        patience: Duration::from_secs(20),
        longest: 1000,
        longest_unpacked: 2000,
        limits: Limits {
            planes: 9,
            sprites: 9,
            filters: 9,
        },
        largest_texture: 1000,
        checks_seal: true,
        places: Places {
            sprites: Some(drawings),
            kept: 1 << 20,
            longest: 1 << 20,
            ..Places::default()
        },
        ..DarkroomCare::default()
    };
    house
}

fn packed(text: &str) -> Vec<u8> {
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::fast());
    packed.write_all(text.as_bytes()).unwrap();
    packed.finish().unwrap()
}

/// What a client says of a drawing with this name in the corner of a room.
fn scene(name: &str, room: i32) -> Vec<u8> {
    let sprite = format!(r#"{{"name":"{name}","x":0,"y":0,"width":2,"height":1}}"#);
    let scene = format!(r#"{{ "sprites" : [{sprite}],"roomid" : {room}"#);
    packed(&seal(&scene, room, 1_700_000_000_000, 0))
}

fn toner(tables: &mut Tables) {
    let mut toner = sample::article(8);
    Arc::make_mut(&mut toner.definition).kind = Kind::named("background_toner");
    tables.catalogue.push(toner);
    let mut stored = sample::stored(80, 1);
    stored.article = 8;
    (stored.place.room, stored.place.x, stored.place.y) = (1, 2, 1);
    "1:9:126:126".clone_into(&mut stored.state);
    tables.furniture.insert(80, stored);
}

/// A lamp there as well, which is off.
fn lamp(tables: &mut Tables) {
    let mut lamp = sample::article(9);
    let definition = Arc::make_mut(&mut lamp.definition);
    (definition.kind, definition.states) = (Kind::named("default"), 2);
    tables.catalogue.push(lamp);
    let mut stored = sample::stored(81, 1);
    stored.article = 9;
    (stored.place.room, stored.place.x, stored.place.y) = (1, 3, 1);
    "0".clone_into(&mut stored.state);
    tables.furniture.insert(81, stored);
}

#[tokio::test]
async fn the_hotel_draws_what_a_client_says_there_is_to_see() {
    let folder = Folder::new("drawn");
    let house = darkroom(&folder);
    let world = World::open(house, |tables| {
        photographer(tables);
        toner(tables);
        lamp(tables);
    })
    .await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    // The room has told the hotel what is behind it once this is written down.
    one.say(99, |body| {
        body.write_i32(81);
        body.write_i32(0);
    })
    .await;
    let state = |tables: &Tables| tables.furniture[&81].state.clone();
    world.keeps(state, "1".to_owned()).await;
    send(&mut one, 3226, &scene("flag", 1)).await;
    let file = text(&one.until(PHOTO).await);
    let read = |name: &str| {
        let file = std::fs::read(folder.0.join(name)).unwrap();
        Picture::read(&file, |_, _| true).unwrap()
    };
    let photo = read(&file);
    assert_eq!((photo.width, photo.height), (320, 320));
    let behind = [0xf7, 0xb7, 0x87, 255];
    let corner = [[255; 4], [255; 4], behind];
    assert_eq!(photo.points[..3], corner, "the toner says what is behind");
    assert_eq!(photo.points[320], behind);
    let small = read(&file.replace(".png", "_small.png"));
    assert_eq!((small.width, small.height), (110, 110));

    // It is a photo like any other.
    buy(&mut one).await;
    one.until(BOUGHT).await;

    send(&mut one, 1982, &scene("flag", 1)).await;
    assert_eq!(one.until(SAVED).await, [1, 0]);
    let room = read("1.png");
    assert_eq!((room.width, room.points[0]), (110, [255; 4]));
}

#[tokio::test]
async fn what_a_client_makes_up_is_not_drawn() {
    let folder = Folder::new("unsealed");
    let world = World::open(darkroom(&folder), photographer).await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    let error = "Failed to create your picture. *sadpanda*";
    for sent in [
        scene("flag", 2),
        packed(r#"{"roomid":1}"#),
        packed("nothing"),
        packed(&" ".repeat(2001)),
        scene("flag", 1)[..20].to_vec(),
        [&scene("flag", 1)[..2], &[0; 1000]].concat(),
        picture(320, 320),
    ] {
        assert_eq!(fail(&mut one, &sent).await, error);
    }
    assert_eq!(folder.files(), ["drawings"]);
    send(&mut one, 3226, &scene("flag", 1)).await;
    assert_ne!(text(&one.until(PHOTO).await), "", "the next is drawn");
}

#[tokio::test]
async fn one_photo_is_drawn_at_a_time_for_everybody() {
    let folder = Folder::new("busy");
    let mut house = darkroom(&folder);
    // Whoever is asked for a picture does not answer until the test lets them.
    let slow = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let patience = Duration::from_secs(20);
    house.camera.pause = 15;
    house.camera.darkroom.fetching = Some(FetchCare {
        most: 1,
        patience,
        patience_to_connect: patience,
        patience_to_read: patience,
        longest: 1000,
        largest: 1000,
        trusted: vec!["127.0.0.1".to_owned()],
    });
    let world = World::open(house, |tables| {
        photographer(tables);
        with(tables, 2, |account| grant(account, "acc_camera"));
        with(tables, 3, |account| grant(account, "acc_camera"));
    })
    .await;
    let mut one = world.let_in(1).await;
    one.go_to(1).await;
    let far = format!("http://{}/a.png", slow.local_addr().unwrap());
    send(&mut one, 3226, &scene(&far, 1)).await;
    let (caller, _) = tokio::task::spawn_blocking(move || slow.accept())
        .await
        .unwrap()
        .unwrap();
    let busy = "The camera is busy right now. Please try again in a moment.";
    send(&mut one, 1982, &scene("flag", 1)).await;
    assert_eq!(text(&one.until(ALERT).await), busy);
    assert_eq!(one.until(SAVED).await, [0, 0]);

    // One more waits, and then there is no room.
    let mut two = world.let_in(2).await;
    two.go_to(1).await;
    send(&mut two, 3226, &scene("flag", 1)).await;
    let mut three = world.let_in(3).await;
    three.go_to(1).await;
    assert_eq!(fail(&mut three, &scene("flag", 1)).await, busy);

    drop(caller);
    assert_ne!(text(&one.until(PHOTO).await), "", "it is left out");
    assert_ne!(text(&two.until(PHOTO).await), "");
    // It has cost no turn.
    send(&mut three, 3226, &scene("flag", 1)).await;
    assert_ne!(text(&three.until(PHOTO).await), "");
}
