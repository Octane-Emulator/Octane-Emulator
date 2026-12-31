//! Giving furniture for a box, and opening that.

use std::sync::Arc;
use std::time::Duration;

use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::furniture::Article;
use octane_server::purse::{Currency, Purse};
use octane_server::recycler::{Prize, RecyclerCare};
use octane_server::sample;
use octane_server::shop::ShopCare;
use octane_server::trade::TradeCare;

use crate::memory::Tables;
use crate::people::{rooms, together, with};
use crate::world::{Client, World};

const UNWRAPPED: u16 = 56;
const FINISHED: u16 = 468;
const NEW_BUBBLE: u16 = 2580;
const FAILED: u16 = 1404;
const ON_THE_TABLE: u16 = 2024;
const TRADING: u16 = 2505;
const NEW: u16 = 2103;
const MONEY: u16 = 2275;
const WHISPERED: u16 = 2704;
const GONE_FROM_ROOM: u16 = 2703;
const ALL_REMOVED: u16 = 2813;
const OUT_OF_DATE: u16 = 3151;
const PRIZES: u16 = 3164;
const STATE: u16 = 3433;

/// The box that stands in room 1, which is user 1's.
const BOX: i32 = 5;

fn called(id: i32, name: &str) -> Article {
    let mut article = sample::article(id);
    name.clone_into(&mut Arc::make_mut(&mut article.definition).name);
    article
}

/// The recycler takes two things. User 2 has chairs, 21 to 24, a rented one, 25, and something it does not take, 26.
fn recycler(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![
        called(1, "chair"),
        Article {
            is_recyclable: false,
            ..called(2, "mine")
        },
        called(3, "ecotron_box"),
        called(4, "lamp"),
        called(6, "matic_box"),
    ];
    tables.prizes = vec![
        (1, Prize::Furniture(4)),
        (5, Prize::Bubble(40)),
        (3, Prize::Furniture(99)),
    ];
    for id in 21..27 {
        tables.furniture.insert(id, sample::stored(id, 2));
    }
    tables.furniture.get_mut(&25).unwrap().rented_until = Some(i64::from(i32::MAX));
    tables.furniture.get_mut(&26).unwrap().article = 2;
    let mut stands = sample::stored(BOX, 1);
    stands.article = 3;
    "24-10-2026".clone_into(&mut stands.state);
    (stands.place.room, stands.place.x, stands.place.y) = (1, 2, 1);
    tables.furniture.insert(BOX, stands);
    tables.money.insert((2, 0), 50);
    with(tables, 2, |account| {
        account.purse = Purse::new([(Currency::DUCKETS, 50)]);
    });
}

/// There is nothing to be had on level 3, so that nobody ever draws it.
fn house(costs: i32, pause: i32, box_: &str) -> House {
    House {
        recycler: RecyclerCare::new(true, box_, costs, pause, [(1, 1), (3, i32::MAX)].into()),
        shop: ShopCare {
            recycler_slots: 2,
            ..ShopCare::default()
        },
        ..World::house()
    }
}

async fn come(world: &World, user: i32) -> Client {
    let mut client = world.log_in(user).await;
    client.say(3150, |_| {}).await;
    client.until(994).await;
    client
}

async fn give(client: &mut Client, items: &[i32]) {
    client
        .say(2771, |body| {
            body.write_i32(items.len().try_into().unwrap());
            for item in items {
                body.write_i32(*item);
            }
        })
        .await;
}

async fn finished(client: &mut Client) -> (i32, i32) {
    let told = client.until(FINISHED).await;
    let mut body = PacketReader::new(&told);
    (body.read_i32().unwrap(), body.read_i32().unwrap())
}

async fn state(client: &mut Client) -> (i32, i32) {
    client.say(1342, |_| {}).await;
    let told = client.until(STATE).await;
    let mut body = PacketReader::new(&told);
    (body.read_i32().unwrap(), body.read_i32().unwrap())
}

#[tokio::test]
async fn what_somebody_gives_becomes_a_box() {
    let world = World::open(house(10, 60, "matic_box"), recycler).await;
    let mut client = come(&world, 2).await;
    assert_eq!(state(&mut client).await, (1, 0));

    give(&mut client, &[23, 21]).await;
    let money = client.until(MONEY).await;
    assert_eq!(money, [0, 0, 0, 40, 0xff, 0xff, 0xff, 0xf6, 0, 0, 0, 0]);
    let gone = client.until(ALL_REMOVED).await;
    assert_eq!(gone, [0, 0, 0, 2, 0, 0, 0, 23, 0, 0, 0, 21], "as given");
    client.until(NEW).await;
    assert_eq!(finished(&mut client).await, (1, 5000));
    client.until(OUT_OF_DATE).await;
    world.change(|tables| {
        assert_eq!(tables.boxed[&5000], 4);
        assert!(!tables.furniture.contains_key(&21));
        let given = &tables.furniture[&5000];
        assert_eq!(given.article, 6);
        assert_eq!(given.state.len(), 10, "{}", given.state);
    });

    // The next has to wait.
    let (is, wait) = state(&mut client).await;
    assert!(is == 3 && (50..=60).contains(&wait), "{is} {wait}");
    give(&mut client, &[22, 24]).await;
    client.until(FAILED).await;
    assert_eq!(finished(&mut client).await, (2, 0));
    assert!(world.change(|tables| tables.furniture.contains_key(&22)));
}

#[tokio::test]
async fn the_recycler_takes_only_what_it_may() {
    let world = World::open(house(0, 0, ""), recycler).await;
    let mut client = come(&world, 2).await;
    // Too few, too many, the same twice, what is not theirs, what is rented and what it does not take.
    for items in [
        &[21][..],
        &[21, 22, 23],
        &[21, 21],
        &[21, BOX],
        &[21, 25],
        &[21, 26],
        &[0; 40],
    ] {
        give(&mut client, items).await;
        client.until(FAILED).await;
        assert_eq!(finished(&mut client).await, (2, 0), "{items:?}");
    }
    assert_eq!(world.change(|tables| tables.furniture.len()), 7);
    give(&mut client, &[21, 22]).await;
    assert_eq!(finished(&mut client).await, (1, 5000));
}

#[tokio::test]
async fn nobody_gets_a_box_for_what_lies_on_a_trading_table() {
    let trading = TradeCare {
        is_open: true,
        pause: Duration::ZERO,
        ..TradeCare::default()
    };
    let house = House {
        trading,
        ..house(0, 0, "")
    };
    let world = World::open(house, |tables| {
        recycler(tables);
        for room in tables.rooms.values_mut() {
            room.trade_mode = 2;
        }
        with(tables, 1, |_| {});
    })
    .await;
    let [mut other, mut client] = together(&world).await;
    client.say(3150, |_| {}).await;
    client.until(994).await;
    other.say(1481, |body| body.write_i32(1)).await;
    client.until(TRADING).await;
    for item in [21, 22] {
        client.say(3107, |body| body.write_i32(item)).await;
        client.until(ON_THE_TABLE).await;
    }
    // Neither for all of that, nor for one of it and something else.
    for items in [[21, 22], [22, 23]] {
        give(&mut client, &items).await;
        assert_eq!(finished(&mut client).await, (2, 0), "{items:?}");
    }
    assert_eq!(world.change(|tables| tables.furniture.len()), 7);
    give(&mut client, &[23, 24]).await;
    assert_eq!(finished(&mut client).await, (1, 5000));
}

#[tokio::test]
async fn nothing_is_taken_when_nothing_comes_of_it() {
    let world = World::open(house(10, 60, ""), recycler).await;
    let mut client = come(&world, 2).await;
    // Somebody else has it by now.
    world.change(|tables| tables.furniture.get_mut(&22).unwrap().owner = 3);
    give(&mut client, &[21, 22]).await;
    client.until(FAILED).await;
    assert_eq!(finished(&mut client).await, (2, 0));
    assert_eq!(state(&mut client).await, (1, 0), "nor do they have to wait");
    give(&mut client, &[21, 23]).await;
    assert_eq!(finished(&mut client).await, (1, 5000));

    // Whoever cannot pay gets nothing.
    let world = World::open(house(51, 0, ""), recycler).await;
    let mut client = come(&world, 2).await;
    give(&mut client, &[21, 22]).await;
    client.until(FAILED).await;
    assert_eq!(finished(&mut client).await, (2, 0));
}

#[tokio::test]
async fn a_closed_recycler_says_so() {
    let mut closed = house(0, 0, "");
    closed.recycler.is_open = false;
    let world = World::open(closed, recycler).await;
    let mut client = come(&world, 2).await;
    assert_eq!(state(&mut client).await, (2, 0));
    give(&mut client, &[21, 22]).await;
    assert_eq!(finished(&mut client).await, (2, 0));
    assert!(!client.so_far().await.contains(&FAILED));
}

#[tokio::test]
async fn what_there_is_to_win_is_told() {
    let world = World::open(house(0, 0, ""), recycler).await;
    let mut client = come(&world, 2).await;
    client.say(398, |_| {}).await;
    let told = client.until(PRIZES).await;
    let mut body = PacketReader::new(&told);
    // Two levels: what is on the third is no furniture.
    let numbers = [0; 4].map(|_| body.read_i32().unwrap());
    assert_eq!(numbers, [2, 1, 1, 1]);
    assert_eq!(body.read_string().unwrap(), "lamp");
}

#[tokio::test]
async fn whoever_has_a_lock_on_their_account_pays_nothing() {
    for costs in [10, 0] {
        let world = World::open(house(costs, 0, ""), |tables| {
            recycler(tables);
            with(tables, 2, |account| account.is_safety_locked = true);
        })
        .await;
        let mut client = come(&world, 2).await;
        give(&mut client, &[21, 22]).await;
        // It is only for what costs something.
        let right = if costs > 0 { (2, 0) } else { (1, 5000) };
        assert_eq!(finished(&mut client).await, right);
    }
}

/// Somebody opens the box in room 1.
async fn open(client: &mut Client) {
    client.settle_in(1).await;
    client.say(3558, |body| body.write_i32(BOX)).await;
}

#[tokio::test]
async fn a_box_becomes_what_is_in_it() {
    let world = World::open(house(0, 0, ""), |tables| {
        recycler(tables);
        tables.boxed.insert(BOX, 4);
    })
    .await;
    // It is not theirs, whatever they may do there.
    let mut other = come(&world, 2).await;
    open(&mut other).await;
    assert!(!other.so_far().await.contains(&UNWRAPPED));

    let mut owner = come(&world, 1).await;
    open(&mut owner).await;
    let new = owner.until(NEW).await;
    assert_eq!(new.last_chunk(), Some(&6000_i32.to_be_bytes()));
    owner.until(OUT_OF_DATE).await;
    let told = owner.until(UNWRAPPED).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_string().unwrap(), "s");
    assert_eq!(body.read_i32().unwrap(), 1004);
    assert_eq!(body.read_string().unwrap(), "lamp");
    assert_eq!(body.read_i32().unwrap(), 6000);
    assert_eq!(body.read_string().unwrap(), "s");
    assert!(body.read_bool().unwrap());
    assert_eq!(body.read_string().unwrap(), "24-10-2026");
    for client in [&mut owner, &mut other] {
        let gone = client.until(GONE_FROM_ROOM).await;
        assert_eq!(gone, [&b"\0\x015\0"[..], &[0, 0, 0, 1], &[0; 5]].concat());
    }
}

#[tokio::test]
async fn a_bubble_comes_out_of_a_box() {
    let world = World::open(house(0, 0, ""), |tables| {
        recycler(tables);
        tables.boxed.insert(BOX, -40);
    })
    .await;
    let mut owner = come(&world, 1).await;
    open(&mut owner).await;
    assert_eq!(owner.until(NEW_BUBBLE).await.last(), Some(&40));
    let told = owner.until(UNWRAPPED).await;
    let mut body = PacketReader::new(&told);
    assert_eq!(body.read_string().unwrap(), "chat_style");
    assert_eq!(body.read_i32().unwrap(), 40);
    owner.until(GONE_FROM_ROOM).await;
}

#[tokio::test]
async fn an_empty_box_goes_all_the_same() {
    let world = World::open(house(0, 0, ""), recycler).await;
    let mut owner = come(&world, 1).await;
    open(&mut owner).await;
    let told = owner.until(WHISPERED).await;
    let mut body = PacketReader::new(&told);
    body.read_i32().unwrap();
    assert!(body.read_string().unwrap().starts_with("Oops!"));
    assert_eq!([body.read_i32().unwrap(), body.read_i32().unwrap()], [0, 2]);
    owner.until(GONE_FROM_ROOM).await;
    assert!(!world.change(|tables| tables.furniture.contains_key(&BOX)));
}

#[tokio::test]
async fn only_whoever_has_rights_opens_a_box() {
    let world = World::open(house(0, 0, ""), |tables| {
        recycler(tables);
        // User 2 has left one of theirs in somebody else's room.
        let theirs = tables.furniture.get_mut(&BOX).unwrap();
        theirs.owner = 2;
        tables.boxed.insert(BOX, 4);
    })
    .await;
    let mut guest = come(&world, 2).await;
    open(&mut guest).await;
    assert!(!guest.so_far().await.contains(&UNWRAPPED));
    assert!(world.change(|tables| tables.furniture.contains_key(&BOX)));
}
