//! What people do by the buttons of their clients, and boxes that give them tags and effects.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::Definition;
use polaris_game::furniture::Kind;
use polaris_game::furniture::wired::Wardrobe;
use polaris_protocol::PacketReader;
use polaris_server::chat::Word;
use polaris_server::{House, sample};

use crate::memory::Tables;
use crate::people::*;
use crate::wired::set;
use crate::world::{Client, World};

const ACTS: u16 = 1631;
const DANCES: u16 = 2233;
const WEARS: u16 = 1167;
const TAGS: u16 = 1255;
const SET: u16 = 1155;
const NOT_SET: u16 = 156;

/// The boxes there are.
const WAVES: i32 = 10;
const TAGGER: i32 = 11;
const DRESSER: i32 = 12;

/// The usual rooms. Whoever waves in room 1 is given a tag, and an effect.
fn boxes(tables: &mut Tables) {
    rooms(tables);
    let boxes = [
        (
            WAVES,
            "wf_trg_user_performs_action",
            r#"{"selectedAction":1}"#,
        ),
        (
            TAGGER,
            "wf_act_add_tag",
            r#"{"tag":"wavers","userSource":0}"#,
        ),
        (
            DRESSER,
            "wf_act_give_effect",
            r#"{"effectId":7,"priority":1,"userSource":0}"#,
        ),
    ];
    for (id, behaviour, setup) in boxes {
        let mut article = sample::article(id);
        article.definition = Arc::new(Definition {
            kind: Kind::named(behaviour),
            service: polaris_game::furniture::Service::default(),
            height: 0.5,
            allows_walking: true,
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
        let mut item = sample::stored(id, 1);
        item.article = id;
        item.place.room = 1;
        (item.place.x, item.place.y) = (2, 2);
        item.place.z = f64::from(id - WAVES) * 0.5;
        setup.clone_into(&mut item.setup);
        tables.furniture.insert(id, item);
    }
}

async fn press(client: &mut Client, header: u16, value: i32) {
    client.breathe().await;
    client.say(header, |body| body.write_i32(value)).await;
}

/// What a packet says about a unit: two numbers.
fn pair(body: &[u8]) -> (i32, i32) {
    let mut body = PacketReader::new(body);
    (body.read_i32().unwrap(), body.read_i32().unwrap())
}

/// The tags somebody is said to have.
fn tags(body: &[u8]) -> (i32, Vec<String>) {
    let mut body = PacketReader::new(body);
    let (unit, count) = (body.read_i32().unwrap(), body.read_i32().unwrap());
    let tags = (0..count).map(|_| body.read_string().unwrap().into_owned());
    (unit, tags.collect())
}

/// Waits until this is in the book.
async fn written(world: &World, what: &str) {
    for _ in 0..500 {
        if world.change(|tables| tables.book.iter().any(|line| line == what)) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{what:?} is not written down");
}

#[tokio::test]
async fn others_see_what_somebody_does() {
    let world = World::with(rooms).await;
    let [mut one, mut two] = together(&world).await;
    press(&mut one, 2456, 1).await;
    let (unit, what) = pair(&two.until(ACTS).await);
    assert_eq!(what, 1);
    press(&mut one, 2080, 1).await;
    assert_eq!(pair(&two.until(DANCES).await), (unit, 1));

    press(&mut one, 1975, 7).await;
    let mut seen = String::new();
    while !seen.contains("/sign 7/") {
        let states = two.until(1640).await;
        seen = String::from_utf8_lossy(&states).into_owned();
    }
    press(&mut one, 2235, 1).await;
    while !seen.contains("/sit ") {
        let states = two.until(1640).await;
        seen = String::from_utf8_lossy(&states).into_owned();
    }
}

#[tokio::test]
async fn somebody_without_the_club_neither_kisses_nor_twists() {
    let world = World::with(rooms).await;
    let [mut one, _two] = together(&world).await;
    press(&mut one, 2456, 2).await;
    press(&mut one, 2080, 3).await;
    press(&mut one, 2080, 1).await;
    assert_eq!(pair(&one.until(DANCES).await).1, 1);
}

#[tokio::test]
async fn whoever_waves_is_given_a_tag_that_stays_theirs() {
    let world = World::with(|tables| {
        boxes(tables);
        with(tables, 2, |account| account.tags = vec!["old".to_owned()]);
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    press(&mut two, 2456, 1).await;
    let (unit, given) = tags(&one.until(TAGS).await);
    assert_eq!(given, ["old", "wavers"]);
    written(&world, "2 has the tags old;wavers").await;
    assert_eq!(pair(&one.until(WEARS).await), (unit, 7));

    // They still have them in another room, where anybody can ask.
    two.go_to(2).await;
    one.go_to(2).await;
    one.so_far().await;
    press(&mut one, 17, 0).await;
    assert_eq!(tags(&one.until(TAGS).await), (0, given));
}

#[tokio::test]
async fn who_was_let_by_is_known_after_a_room_was_closed_on_purpose() {
    const LETS_BY: i32 = 13;
    let world = World::with(|tables| {
        boxes(tables);
        let mut article = sample::article(LETS_BY);
        article.definition = Arc::new(Definition {
            kind: Kind::named("wf_cnd_first_trg"),
            ..(*article.definition).clone()
        });
        tables.catalogue.push(article);
        let mut item = sample::stored(LETS_BY, 1);
        item.article = LETS_BY;
        item.place = tables.furniture[&DRESSER].place.clone();
        item.place.z = 1.5;
        tables.furniture.insert(LETS_BY, item);
        with(tables, 1, |one| grant(one, "cmd_unload"));
    })
    .await;
    let users = |world: &World| {
        world.change(|tables| tables.furniture.get(&LETS_BY).unwrap().setup.clone())
    };
    let [mut one, mut two] = together(&world).await;
    // The first is written down with the next cycle, and after that it takes ten seconds.
    press(&mut two, 2456, 1).await;
    for _ in 0..500 {
        if users(&world) == r#"{"users":[2]}"# {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(users(&world), r#"{"users":[2]}"#);
    press(&mut one, 2456, 1).await;
    one.until(WEARS).await;
    talk(&mut one, ":unload").await;
    one.until(122).await;
    one.go_to(1).await;
    assert_eq!(users(&world), r#"{"users":[2,1]}"#);
}

#[tokio::test]
async fn boxes_only_give_the_effects_the_hotel_lets_them() {
    let mut house = House {
        releases: "TEST".to_owned(),
        ..House::default()
    };
    house.wired.wardrobe = Arc::new(Wardrobe {
        offered: vec![7],
        barred: [9].into(),
    });
    let world = World::open(house, |tables| {
        boxes(tables);
        let article = tables
            .catalogue
            .iter_mut()
            .find(|article| article.definition.id == DRESSER);
        let definition = &mut article.unwrap().definition;
        Arc::make_mut(definition).kind = Kind::named("wf_act_give_user_effect");
        tables.furniture.get_mut(&DRESSER).unwrap().setup = String::new();
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    set(&mut one, 2281, DRESSER, &[8, 0], "").await;
    one.until(NOT_SET).await;
    set(&mut one, 2281, DRESSER, &[7, 0], "").await;
    one.until(SET).await;
    press(&mut one, 2456, 1).await;
    assert_eq!(pair(&one.until(WEARS).await).1, 7);
}

#[tokio::test]
async fn a_tag_is_put_in_words_the_hotel_wants_to_read() {
    let world = World::with(|tables| {
        boxes(tables);
        tables.words.push(Word {
            text: "darn".to_owned(),
            replacement: "bobba".to_owned(),
            ..Word::default()
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    set(&mut one, 2281, TAGGER, &[0], " darn ").await;
    one.until(SET).await;
    press(&mut one, 2456, 1).await;
    assert_eq!(tags(&one.until(TAGS).await).1, ["bobba"]);
}
