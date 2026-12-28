//! Taking photos over a connection, and what people do with them.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use polaris_game::furniture::{Kind, Mount};
use polaris_protocol::PacketReader;
use polaris_server::camera::Mode;
use polaris_server::house::House;
use polaris_server::purse::{Currency, Purse};
use polaris_server::sample;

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
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("polaris-camera-{name}-{}", std::process::id());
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

/// User 1 may take photos, has 5 credits and 3 diamonds, and room 1.
fn photographer(tables: &mut Tables) {
    rooms(tables);
    let mut article = sample::article(7);
    let definition = Arc::make_mut(&mut article.definition);
    (definition.kind, definition.mount) = (Kind::named("external_image"), Mount::Wall);
    tables.catalogue.push(article);
    with(tables, 1, |account| {
        grant(account, "acc_camera");
        account.purse = Purse::new([(Currency::CREDITS, 5), (DIAMONDS, 3)]);
    });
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
    tokio::time::sleep(std::time::Duration::from_millis(260)).await;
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
    tokio::time::sleep(std::time::Duration::from_millis(2020)).await;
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
