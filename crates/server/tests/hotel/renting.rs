//! What is rented, over a connection: what it costs to keep it, and that it goes.

use std::sync::Arc;
use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::purse::{Currency, Purse};
use polaris_server::sample;
use polaris_server::shop::{Assortment, StoredOffer, StoredPage};

use crate::memory::Tables;
use crate::people::{now, with};
use crate::world::{Client, World, number};

const PRICE: u16 = 35;
const CREDITS: u16 = 3475;
const POINTS: u16 = 2275;
const CHANGED_IN_ROOM: u16 = 3776;
const CHANGED: u16 = 104;
const GONE_FROM_ROOM: u16 = 2703;
const GONE: u16 = 159;
const ALERT: u16 = 3801;
const A_DAY: i64 = 86_400;

fn offer(id: i32, rented_for: i32, credits: i32, points: i32) -> StoredOffer {
    StoredOffer {
        id,
        contents: "1".to_owned(),
        page: 1,
        name: format!("offer {id}"),
        credits,
        points,
        currency: 5,
        amount: 1,
        rented_for,
        is_cheaper_by_the_dozen: true,
        finds: id + 1000,
        ..StoredOffer::default()
    }
}

/// Room 1 belongs to user 1, who rents lamp 5 in it and lamp 6 with them, both until so many seconds from
/// now. Lamp 7 is their own.
fn rented(seconds: i64) -> impl FnOnce(&mut Tables) {
    move |tables| {
        let mut room = sample::room(1);
        (room.owner_id, room.owner_name) = (1, "user-1".to_owned());
        tables.rooms.insert(1, room);
        let mut lamp = sample::article(1);
        "lamp".clone_into(&mut Arc::make_mut(&mut lamp.definition).name);
        tables.catalogue = vec![lamp];
        for id in 5..8 {
            let mut lamp = sample::stored(id, 1);
            lamp.rented_until = (id < 7).then_some(now() + seconds);
            if id == 5 {
                (lamp.place.room, lamp.place.x, lamp.place.y) = (1, 2, 2);
            }
            tables.furniture.insert(id, lamp);
        }
        tables.assortment = Assortment {
            pages: vec![StoredPage {
                id: 1,
                parent: -1,
                layout: "default_3x3".to_owned(),
                min_rank: 1,
                is_visible: true,
                is_enabled: true,
                ..StoredPage::default()
            }],
            offers: vec![offer(1, 0, 60, 0), offer(2, 7, 3, 2)],
            ..Assortment::default()
        };
        for (currency, much) in [(-1, 100), (5, 50)] {
            tables.money.insert((1, currency), much);
        }
        with(tables, 1, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 100), (Currency::new(5), 50)]);
        });
    }
}

async fn ask_price(client: &mut Client, name: &str, is_for_good: bool) {
    client
        .say(2518, |body| {
            body.write_bool(false);
            body.write_string(name).unwrap();
            body.write_bool(is_for_good);
        })
        .await;
}

async fn price(client: &mut Client) -> (String, bool, [i32; 3]) {
    let body = client.until(PRICE).await;
    let mut body = PacketReader::new(&body);
    assert!(!body.read_bool().unwrap());
    let name = body.read_string().unwrap().into_owned();
    let is_for_good = body.read_bool().unwrap();
    let costs = [(); 3].map(|()| body.read_i32().unwrap());
    (name, is_for_good, costs)
}

/// Logs somebody in, and waits until it is known what they have with them.
async fn at_home(world: &World, user: i32) -> Client {
    let mut client = world.log_in(user).await;
    client.say(3150, |_| {}).await;
    client.until(994).await;
    client
}

async fn keep_in_room(client: &mut Client, item: i32, is_for_good: bool) {
    client
        .say(1071, |body| {
            body.write_bool(false);
            body.write_i32(item);
            body.write_bool(is_for_good);
        })
        .await;
}

async fn keep(client: &mut Client, item: i32, is_for_good: bool) {
    client
        .say(2115, |body| {
            body.write_i32(item);
            body.write_bool(is_for_good);
        })
        .await;
}

fn until(world: &World, item: i32) -> Option<i64> {
    world.change(|tables| tables.furniture[&item].rented_until)
}

fn money(world: &World) -> (i32, i32) {
    world.change(|tables| (tables.money[&(1, -1)], tables.money[&(1, 5)]))
}

#[tokio::test]
async fn a_week_and_a_lamp_for_good_have_a_price_each() {
    let world = World::with(rented(A_DAY)).await;
    let mut one = at_home(&world, 1).await;
    // What there is not is not answered.
    ask_price(&mut one, "chair", false).await;
    ask_price(&mut one, "LAMP", false).await;
    let week = ("LAMP".to_owned(), false, [3, 2, 5]);
    assert_eq!(price(&mut one).await, week);
    ask_price(&mut one, "lamp", true).await;
    assert_eq!(price(&mut one).await, ("lamp".to_owned(), true, [60, 0, 5]));
}

#[tokio::test]
async fn a_lamp_in_the_room_is_kept_for_a_week_and_then_for_good() {
    let world = World::with(rented(A_DAY)).await;
    let mut one = at_home(&world, 1).await;
    one.go_to(1).await;
    let before = until(&world, 5).unwrap();
    keep_in_room(&mut one, 5, false).await;
    one.until(CHANGED_IN_ROOM).await;
    assert_eq!(until(&world, 5), Some(before + 7 * A_DAY));
    assert_eq!(money(&world), (97, 48));
    keep_in_room(&mut one, 5, true).await;
    one.until(CHANGED_IN_ROOM).await;
    assert_eq!(until(&world, 5), None);
    assert_eq!(money(&world), (37, 48));
    // It is theirs now, and there is nothing more to pay for.
    keep_in_room(&mut one, 5, true).await;
    one.breathe().await;
    assert_eq!(money(&world), (37, 48));
}

#[tokio::test]
async fn a_lamp_somebody_has_with_them_is_kept_as_well() {
    let world = World::with(rented(A_DAY)).await;
    let mut one = at_home(&world, 1).await;
    let before = until(&world, 6).unwrap();
    // Their own is nobody's to rent.
    keep(&mut one, 7, false).await;
    keep(&mut one, 6, false).await;
    let credits = one.until(CREDITS).await;
    let credits = PacketReader::new(&credits)
        .read_string()
        .unwrap()
        .into_owned();
    assert_eq!(credits, "97.0");
    one.until(POINTS).await;
    assert_eq!(number(&one.until(CHANGED).await), 6);
    assert_eq!(until(&world, 6), Some(before + 7 * A_DAY));
    keep(&mut one, 6, true).await;
    one.until(CHANGED).await;
    assert_eq!(until(&world, 6), None);
    assert_eq!(money(&world), (37, 48));
}

#[tokio::test]
async fn whoever_cannot_pay_or_may_not_keeps_nothing() {
    let world = World::with(|tables| {
        rented(A_DAY)(tables);
        tables.money.insert((1, -1), 2);
        with(tables, 2, |account| account.is_safety_locked = true);
        let mut lamp = sample::stored(8, 2);
        lamp.rented_until = Some(now() + A_DAY);
        tables.furniture.insert(8, lamp);
    })
    .await;
    let mut one = at_home(&world, 1).await;
    let before = until(&world, 6);
    keep(&mut one, 6, false).await;
    one.breathe().await;
    assert_eq!((until(&world, 6), money(&world)), (before, (2, 50)));
    let mut two = at_home(&world, 2).await;
    keep(&mut two, 8, false).await;
    two.until(ALERT).await;
}

#[tokio::test]
async fn what_has_run_out_is_gone_for_good() {
    let world = World::with(rented(1)).await;
    let mut one = at_home(&world, 1).await;
    one.go_to(1).await;
    // It is looked every half a minute.
    tokio::time::sleep(Duration::from_secs(31)).await;
    let told = one.so_far().await;
    assert!(told.contains(&GONE_FROM_ROOM), "{told:?}");
    assert!(told.contains(&GONE), "{told:?}");
    world
        .wait_for(|tables| tables.furniture.keys().eq(&[7]))
        .await;
}
