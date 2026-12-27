//! Having furniture, and doing something with it.

use std::io::Write as _;
use std::path::PathBuf;
use std::time::Duration;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use polaris_game::Direction;
use polaris_protocol::PacketReader;
use polaris_server::furniture::StoredItem;
use polaris_server::furniture::drawing::Drawings;
use polaris_server::{House, sample};

use crate::memory::Tables;
use crate::world::{Client, World, number};

const FRONT: u16 = 122;
const INVENTORY: u16 = 994;
const REFUSED: u16 = 1992;

/// Rooms 1 and 2 belong to users 1 and 2, and each of these is a box somebody has.
fn boxes(boxes: impl IntoIterator<Item = StoredItem>) -> impl FnOnce(&mut Tables) {
    move |tables| {
        for id in [1, 2] {
            let mut room = sample::room(id);
            room.owner_id = id;
            tables.rooms.insert(id, room);
        }
        tables.catalogue.push(sample::article(1));
        tables.furniture = boxes.into_iter().map(|item| (item.id, item)).collect();
    }
}

fn in_room(mut item: StoredItem, room: i32, x: i32, y: i32) -> StoredItem {
    (item.place.room, item.place.x, item.place.y) = (room, x, y);
    item
}

async fn put_down(client: &mut Client, item: i32, x: i32, y: i32) {
    client
        .say(1258, |body| {
            body.write_string(&format!("{item} {x} {y} 0")).unwrap();
        })
        .await;
}

async fn pick_up(client: &mut Client, item: i32) {
    client
        .say(3456, |body| {
            body.write_i32(10);
            body.write_i32(item);
        })
        .await;
}

/// The numbers of everything somebody has, as their client is told.
async fn inventory(client: &mut Client) -> Vec<i32> {
    client.say(3150, |_| {}).await;
    let told = client.until(INVENTORY).await;
    let mut body = PacketReader::new(&told);
    let (_parts, _part, count) = (body.read_i32(), body.read_i32(), body.read_i32().unwrap());
    (0..count)
        .map(|_| {
            let id = body.read_i32().unwrap();
            // Letter, number again, sprite, category, format, state, four switches, time left,
            // rented, room, slot and extra.
            body.read_string().unwrap();
            for _ in 0..4 {
                body.read_i32().unwrap();
            }
            body.read_string().unwrap();
            for _ in 0..4 {
                body.read_bool().unwrap();
            }
            body.read_i32().unwrap();
            body.read_bool().unwrap();
            body.read_i32().unwrap();
            body.read_string().unwrap();
            body.read_i32().unwrap();
            id
        })
        .collect()
}

/// Lets a client ask again what it may not ask twice in a row.
async fn pause() {
    tokio::time::sleep(Duration::from_millis(510)).await;
}

#[tokio::test]
async fn people_have_what_is_theirs_and_in_no_room() {
    let world = World::with(boxes([
        sample::stored(5, 1),
        sample::stored(6, 1),
        sample::stored(7, 2),
        in_room(sample::stored(8, 1), 1, 1, 1),
    ]))
    .await;
    assert_eq!(inventory(&mut world.log_in(1).await).await, [5, 6]);
    assert_eq!(inventory(&mut world.log_in(3).await).await, [0; 0]);
}

#[tokio::test]
async fn something_goes_into_a_room_and_comes_back() {
    let world = World::with(boxes([sample::stored(5, 1)])).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    let mut guest = world.log_in(3).await;
    guest.go_to(1).await;

    put_down(&mut owner, 5, 2, 2).await;
    assert_eq!(number(&guest.until(1534).await), 5, "everybody sees it");
    assert_eq!(
        number(&owner.until(159).await),
        5,
        "it is not theirs to put"
    );
    let place = world.stored(5, 1).await.place;
    assert_eq!((place.x, place.y), (2, 2));
    assert_eq!(inventory(&mut owner).await, [0; 0]);

    // It is gone from the inventory, so it cannot be put down twice.
    put_down(&mut owner, 5, 3, 3).await;
    assert!(!owner.so_far().await.contains(&1534));

    pick_up(&mut owner, 5).await;
    guest.until(2703).await;
    owner.until(2103).await;
    assert_eq!(number(&owner.until(104).await), 5);
    world.stored(5, 0).await;
    pause().await;
    assert_eq!(inventory(&mut owner).await, [5]);
}

/// A folder with the drawing of one piece, which faces one way.
fn folder_with_a_drawing(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("drawings");
    std::fs::create_dir_all(&folder).unwrap();
    let mut packed = ZlibEncoder::new(Vec::new(), Compression::fast());
    let description = br#"{"logic":{"model":{"directions":[90]}}}"#;
    packed.write_all(description).unwrap();
    let packed = packed.finish().unwrap();

    let file = format!("{name}.json");
    let length = |bytes: &[u8]| u16::try_from(bytes.len()).unwrap().to_be_bytes();
    let mut drawing = Vec::new();
    drawing.extend(1_u16.to_be_bytes());
    drawing.extend(length(file.as_bytes()));
    drawing.extend(file.as_bytes());
    drawing.extend([0; 2]); // The upper half of the length.
    drawing.extend(length(&packed));
    drawing.extend(packed);
    std::fs::write(folder.join(format!("{name}.nitro")), drawing).unwrap();
    folder
}

#[tokio::test]
async fn furniture_faces_the_ways_it_is_drawn() {
    let article = sample::article(1);
    let chair = article.definition;
    let house = House {
        drawings: Drawings {
            folder: Some(folder_with_a_drawing(&chair.name)),
            longest: 1 << 20,
        },
        releases: "TEST".to_owned(),
        ..House::default()
    };
    let world = World::open(house, boxes([sample::stored(5, 1)])).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    // Somebody has to look at the drawing first.
    let looked_at = world.change(|tables| tables.catalogue[0].definition.clone());
    for _ in 0..500 {
        if looked_at.drawing.is_known() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }

    put_down(&mut owner, 5, 2, 2).await;
    let place = world.stored(5, 1).await.place;
    assert_eq!(Direction::from_rotation(place.rotation), Direction::East);
}

#[tokio::test]
async fn a_room_opens_with_what_was_left_in_it() {
    let world = World::with(boxes([sample::stored(5, 1)])).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    put_down(&mut owner, 5, 2, 2).await;
    owner.until(159).await;
    owner
        .say(99, |body| {
            body.write_i32(5);
            body.write_i32(0);
        })
        .await;
    owner.until(2376).await;
    owner.say(105, |_| {}).await;

    // Nobody is in it now, and whoever comes next finds what the database has.
    let mut guest = world.log_in(3).await;
    guest.go_to(1).await;
    let told = guest.until(1778).await;
    let mut body = PacketReader::new(&told);
    let owners = body.read_i32().unwrap();
    assert_eq!((owners, body.read_i32().unwrap()), (1, 1));
    assert_eq!(body.read_string().unwrap(), "user-1");
    assert_eq!((body.read_i32().unwrap(), body.read_i32().unwrap()), (1, 5));
    assert_eq!(world.stored(5, 1).await.state, "1");
}

#[tokio::test]
async fn what_a_room_does_not_take_stays_with_its_owner() {
    let world = World::with(boxes([sample::stored(5, 2)])).await;
    let mut client = world.log_in(2).await;
    put_down(&mut client, 5, 2, 2).await;
    client.until(REFUSED).await;

    pause().await;
    client.go_to(1).await;
    put_down(&mut client, 5, 2, 2).await;
    client.until(REFUSED).await;
    assert_eq!(world.stored(5, 0).await.place.room, 0);

    pause().await;
    client.go_to(2).await;
    put_down(&mut client, 5, 2, 2).await;
    assert_eq!(number(&client.until(159).await), 5);
    world.stored(5, 2).await;
}

#[tokio::test]
async fn what_somebody_left_in_anothers_room_is_sent_back_to_them() {
    let world = World::with(boxes([
        in_room(sample::stored(5, 2), 1, 2, 2),
        in_room(sample::stored(6, 3), 1, 2, 2),
    ]))
    .await;
    let mut absent = world.log_in(2).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;

    pick_up(&mut owner, 5).await;
    assert_eq!(number(&absent.until(2103).await), 1);
    absent.until(3151).await;
    assert_eq!(inventory(&mut absent).await, [5]);

    // Whoever is not in the hotel finds it when they come.
    pause().await;
    pick_up(&mut owner, 6).await;
    world.stored(6, 0).await;
    assert_eq!(inventory(&mut world.log_in(3).await).await, [6]);
}

#[tokio::test]
async fn everybody_who_waits_for_a_room_to_open_gets_in() {
    let world = World::with(|tables| {
        boxes([in_room(sample::stored(5, 1), 1, 2, 2)])(tables);
        let slow = Duration::from_millis(200);
        tables.slow_to_furnish.insert(1, slow);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let mut three = world.log_in(3).await;
    for client in [&mut one, &mut two, &mut three] {
        client.ask_for_room(1, "").await;
        client.until(1840).await;
        client.say(2300, |_| {}).await;
    }
    // One of them does not wait.
    two.say(105, |_| {}).await;

    one.until(1778).await;
    three.until(1778).await;
    assert!(!two.so_far().await.contains(&1778));
}

#[tokio::test]
async fn a_room_whose_furniture_is_not_known_stays_shut() {
    let world = World::with(boxes([])).await;
    let mut client = world.log_in(1).await;
    client.ask_for_room(1, "").await;
    client.until(1840).await;
    world.change(|tables| tables.is_down = true);
    client.say(2300, |_| {}).await;
    client.until(FRONT).await;

    world.change(|tables| tables.is_down = false);
    pause().await;
    pause().await;
    client.go_to(1).await;
}

#[tokio::test]
async fn an_inventory_that_could_not_be_read_is_read_when_it_is_asked_for() {
    let world = World::with(boxes([sample::stored(5, 1)])).await;
    world.change(|tables| tables.refuses_inventories = true);
    let mut client = world.log_in(1).await;
    client.say(3150, |_| {}).await;
    assert!(!client.so_far().await.contains(&INVENTORY));

    world.change(|tables| tables.refuses_inventories = false);
    pause().await;
    assert_eq!(inventory(&mut client).await, [5]);
}

#[tokio::test]
async fn a_double_click_is_one_click() {
    let world = World::with(boxes([in_room(sample::stored(5, 1), 1, 2, 2)])).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    for _ in 0..2 {
        owner
            .say(99, |body| {
                body.write_i32(5);
                body.write_i32(0);
            })
            .await;
    }
    owner.until(2376).await;
    assert!(!owner.so_far().await.contains(&2376));

    let (store, _) = tokio::join!(world.close(), owner.farewell());
    assert_eq!(store.tables.lock().unwrap().furniture[&5].state, "1");
}

#[tokio::test]
async fn what_was_done_right_before_the_hotel_closed_counts() {
    let world = World::with(boxes([sample::stored(5, 1)])).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    put_down(&mut owner, 5, 2, 2).await;
    owner.until(1534).await;

    let (store, _) = tokio::join!(world.close(), owner.farewell());
    let room = store.tables.lock().unwrap().furniture[&5].place.room;
    assert_eq!(room, 1);
}
