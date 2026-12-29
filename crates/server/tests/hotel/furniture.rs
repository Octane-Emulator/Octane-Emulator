//! Having furniture, and doing something with it.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use polaris_game::Direction;
use polaris_game::furniture::{Kind, Lights, Mount};
use polaris_protocol::PacketReader;
use polaris_server::furniture::StoredItem;
use polaris_server::furniture::drawing::Drawings;
use polaris_server::room::Access;
use polaris_server::{House, sample};

use crate::memory::Tables;
use crate::world::{Client, World, number};

const FRONT: u16 = 122;
const INVENTORY: u16 = 994;
const LIGHTS: u16 = 2710;
const REFUSED: u16 = 1992;
const USERS: u16 = 374;
const FURNITURE_CHANGED: u16 = 3776;
const LINKED: u16 = 10303;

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
            ..Drawings::default()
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

#[tokio::test]
async fn furniture_that_is_no_mere_box_is_handled_and_used() {
    let of_kind = |id: i32, kind: &str| {
        let mut article = sample::article(id);
        let definition = Arc::make_mut(&mut article.definition);
        definition.kind = Kind::named(kind);
        definition.states = 1;
        definition.service.hands_out = vec![7];
        article
    };
    let world = World::with(|tables| {
        boxes([])(tables);
        tables.catalogue = vec![of_kind(1, "dice"), of_kind(2, "handitem")];
        for (id, kind) in [(5, 1), (6, 2)] {
            let mut item = in_room(sample::stored(id, 1), 1, 1, 1);
            item.article = kind;
            tables.furniture.insert(id, item);
        }
    })
    .await;
    let mut guest = world.log_in(3).await;
    guest.go_to(1).await;
    guest.say(1990, |body| body.write_i32(5)).await;
    let told = guest.until(2376).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(
        (body.read_i32(), body.read_i32()),
        (Ok(5), Ok(-1)),
        "it rolls"
    );
    guest
        .say(99, |body| {
            body.write_i32(6);
            body.write_i32(0);
        })
        .await;
    let told = guest.until(1474).await;
    let mut body = PacketReader::new(&told);
    assert_eq!((body.read_i32(), body.read_i32()), (Ok(0), Ok(7)));
}

/// Room 1 of user 1 with a dimmer in it, by number 5.
fn dimmed(tables: &mut Tables) {
    boxes([])(tables);
    let mut article = sample::article(1);
    let definition = Arc::make_mut(&mut article.definition);
    definition.kind = Kind::named("dimmer");
    definition.mount = Mount::Wall;
    tables.catalogue = vec![article];
    let mut item = in_room(sample::stored(5, 1), 1, 0, 0);
    ":w=1,1 l=1,1 l".clone_into(&mut item.place.wall);
    "1,1,2,#000000,255".clone_into(&mut item.state);
    tables.furniture.insert(5, item);
    let lights = Lights::read("1,1,2,#74F5F5,100;1,2,2,#000000,255;1,3,2,#000000,255");
    tables.lights.insert(1, lights);
}

/// Somebody sets the first light of the dimmer, and applies it.
async fn set_light(client: &mut Client, colour: &str, brightness: i32) {
    client
        .say(1648, |body| {
            body.write_i32(1);
            body.write_i32(1);
            body.write_string(colour).unwrap();
            body.write_i32(brightness);
            body.write_bool(true);
        })
        .await;
}

#[tokio::test]
async fn the_owner_lights_the_room_and_it_stays_so() {
    let world = World::with(dimmed).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    owner.say(2813, |_| {}).await;
    let told = owner.until(LIGHTS).await;
    let mut body = PacketReader::new(&told);
    assert_eq!((body.read_i32(), body.read_i32()), (Ok(3), Ok(1)));

    set_light(&mut owner, "#EA4532", 90).await;
    owner.until(LIGHTS).await;
    world
        .wait_for(|tables| {
            let kept = "2,1,1,#EA4532,90;1,2,2,#000000,255;1,3,2,#000000,255;";
            tables.lights[&1].to_string() == kept
                && tables.furniture[&5].state == "2,1,1,#EA4532,90"
        })
        .await;

    owner.say(2296, |_| {}).await;
    let is_out = |tables: &Tables| tables.furniture[&5].state == "1,1,1,#EA4532,90";
    world.wait_for(is_out).await;
}

#[tokio::test]
async fn light_the_client_does_not_have_is_reported() {
    let mut house = World::house();
    house.watch.reports_forgery = true;
    let world = World::open(house, dimmed).await;
    let mut guest = world.log_in(3).await;
    guest.go_to(1).await;
    set_light(&mut guest, "#123456", 90).await;
    guest.say(2813, |_| {}).await;
    guest.until(LIGHTS).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    set_light(&mut owner, "#EA4532", 75).await;

    world.wait_for(|tables| !tables.calls.is_empty()).await;
    world.change(|tables| {
        // The guest may not set it at all, and nobody is told of that.
        let calls: Vec<_> = tables
            .calls
            .iter()
            .map(|call| (call.reported.0, &*call.text))
            .collect();
        let fault = "User tried to set a moodlight's brightness to out-of-bounds ([76, 255]): 75";
        assert_eq!(calls, [(1, fault)]);
        assert_eq!(tables.furniture[&5].state, "1,1,2,#000000,255");
    });
}

/// Users 1 and 2 each have a booth in their room, two squares from the door, and these lead to each other.
fn booths(change: impl FnOnce(&mut Tables)) -> impl FnOnce(&mut Tables) {
    move |tables| {
        let booth = |id, room, to| {
            let mut booth = in_room(sample::stored(id, room), room, 2, 1);
            booth.place.rotation = 4;
            booth.leads_to = Some(to);
            booth
        };
        boxes([booth(5, 1, 6), booth(6, 2, 5)])(tables);
        tables.catalogue.clear();
        let mut article = sample::article(1);
        Arc::make_mut(&mut article.definition).kind = Kind::named("teleport");
        tables.catalogue.push(article);
        change(tables);
    }
}

/// Puts a password on room 2.
fn lock(tables: &mut Tables) {
    let room = tables.rooms.get_mut(&2).unwrap();
    room.access = Access::Password;
    "secret".clone_into(&mut room.password);
}

async fn press(client: &mut Client, item: i32) {
    client
        .say(99, |body| {
            body.write_i32(item);
            body.write_i32(0);
        })
        .await;
}

async fn relink(client: &mut Client, one: i32, other: i32) -> bool {
    client
        .say(10302, |body| {
            body.write_i32(one);
            body.write_i32(other);
        })
        .await;
    number(&client.until(LINKED).await) == 0
}

/// Whether a packet about people says that somebody has come by this booth.
fn is_by(told: &[u8], booth: i32) -> bool {
    let words = [b"\0\x08teleport".as_slice(), &booth.to_be_bytes()].concat();
    told.windows(words.len()).any(|part| part == words)
}

/// Goes into a room that the hotel has them go to.
async fn arrive(client: &mut Client) -> Vec<u8> {
    client.until(1840).await;
    client.say(2300, |_| {}).await;
    client.until(USERS).await
}

#[tokio::test]
async fn a_booth_leads_to_another_room() {
    let world = World::with(booths(|tables| {
        // It leads through a locked door too.
        lock(tables);
    }))
    .await;
    let mut other = world.log_in(2).await;
    other.go_to(2).await;
    other.so_far().await;
    let mut guest = world.log_in(3).await;
    guest.go_to(1).await;
    press(&mut guest, 5).await;
    assert!(is_by(&arrive(&mut guest).await, 6));
    assert!(is_by(&other.until(USERS).await, 6));
    world.people_in(1, 0).await;
    world.people_in(2, 2).await;

    // And back.
    pause().await;
    pause().await;
    pause().await;
    press(&mut guest, 6).await;
    assert!(is_by(&arrive(&mut guest).await, 5));
    world.people_in(2, 1).await;
}

#[tokio::test]
async fn a_booth_leads_nowhere_one_may_not_go() {
    let world = World::with(booths(|tables| {
        tables.standing(2, 3).is_banned = true;
    }))
    .await;
    let mut guest = world.log_in(3).await;
    guest.go_to(1).await;
    press(&mut guest, 5).await;
    // It opens again, and they are where they were.
    for _ in 0..2 {
        assert_eq!(number(&guest.until(FURNITURE_CHANGED).await), 5);
    }
    world.people_in(1, 1).await;
}

#[tokio::test]
async fn a_locked_room_is_as_good_as_shut_where_the_hotel_says_so() {
    let mut house = World::house();
    house.teleporters_pass_locks = false;
    let world = World::open(
        house,
        booths(|tables| {
            lock(tables);
        }),
    )
    .await;
    let mut guest = world.log_in(3).await;
    guest.go_to(1).await;
    press(&mut guest, 5).await;
    guest.until(FRONT).await;
    world.people_in(1, 0).await;
}

/// The same with hoppers, which do not know of each other.
fn hoppers(change: impl FnOnce(&mut Tables)) -> impl FnOnce(&mut Tables) {
    booths(|tables| {
        for item in tables.furniture.values_mut() {
            item.leads_to = None;
        }
        for article in &mut tables.catalogue {
            Arc::make_mut(&mut article.definition).kind = Kind::named("hopper");
        }
        change(tables);
    })
}

/// Goes into the first room, walks up to the hopper there and uses it.
async fn hop(client: &mut Client) {
    client.go_to(1).await;
    client.walk(2, 2).await;
    for _ in 0..4 {
        pause().await;
    }
    press(client, 5).await;
}

#[tokio::test]
async fn a_hopper_leads_to_another_room() {
    let mut house = World::house();
    // That is of no account to hoppers.
    house.teleporters_pass_locks = false;
    let world = World::open(house, hoppers(|_| {})).await;
    let mut guest = world.log_in(3).await;
    hop(&mut guest).await;
    arrive(&mut guest).await;
    world.people_in(1, 0).await;
    world.people_in(2, 1).await;
}

#[tokio::test]
async fn a_hopper_leads_into_no_room_that_is_shut_to_somebody() {
    for change in [
        lock as fn(&mut Tables),
        |tables| tables.standing(2, 3).is_banned = true,
        |tables| {
            let _ = tables.furniture.remove(&6);
        },
    ] {
        let world = World::with(hoppers(change)).await;
        let mut guest = world.log_in(3).await;
        hop(&mut guest).await;
        // It opens again, and they are where they were.
        for _ in 0..2 {
            assert_eq!(number(&guest.until(FURNITURE_CHANGED).await), 5);
        }
        world.people_in(1, 1).await;
    }
}

#[tokio::test]
async fn people_have_booths_of_theirs_lead_to_each_other() {
    let world = World::with(booths(|tables| {
        let mut third = in_room(sample::stored(7, 1), 1, 3, 1);
        third.place.rotation = 4;
        tables.furniture.insert(7, third);
    }))
    .await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    assert!(!relink(&mut owner, 5, 6).await, "the other is not here");
    pause().await;
    pause().await;
    assert!(relink(&mut owner, 5, 7).await);
    world
        .wait_for(|tables| {
            let leads = |id: i32| tables.furniture[&id].leads_to;
            [leads(5), leads(6), leads(7)] == [Some(7), None, Some(5)]
        })
        .await;
}

#[tokio::test]
async fn whoever_puts_something_where_no_square_is_is_found_out() {
    let mut house = World::house();
    house.watch.reports_forgery = true;
    let world = World::open(house, boxes([sample::stored(5, 1)])).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    put_down(&mut one, 5, 900, 901).await;
    world.wait_for(|tables| !tables.calls.is_empty()).await;
    world.change(|tables| {
        assert_eq!(
            tables.calls[0].text,
            "User [user-1] tried to place a furni with itemId [5] at a tile which is not existing in room [1], \
             tile: [900,901]"
        );
    });
    // It is still theirs to put down.
    tokio::time::sleep(Duration::from_millis(510)).await;
    put_down(&mut one, 5, 2, 2).await;
    let place = world.stored(5, 1).await.place;
    assert_eq!((place.x, place.y), (2, 2));
}
