//! Events that people have in rooms.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::chat::Word;
use polaris_server::event::{EventCare, LASTS, LAYOUT, RoomEvent};
use polaris_server::navigator::EventCategory;
use polaris_server::purse::{Currency, Purse};
use polaris_server::sample;
use polaris_server::shop::{Assortment, StoredOffer, StoredPage};
use serde_json::json;

use crate::friends::{nothing, people};
use crate::memory::Tables;
use crate::people::{now, rooms, together, with};
use crate::world::{Client, World};

const FORBIDDEN: u16 = 3770;
const BOUGHT: u16 = 869;
const FAILED: u16 = 1404;
const WORDED: u16 = 1759;
const EVENT: u16 = 1840;
const PLACES: u16 = 2468;
const NEW_BADGE: u16 = 2493;
const MAY_NOT: u16 = 2599;
const ACTIVITY: u16 = 3082;
const OVER: u16 = 3479;
const TOO_POOR: u16 = 3914;

/// Page 4 is what events are bought on, and page 5 is another. An offer is ten credits.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    let page = |id: i32, layout: &str| StoredPage {
        id,
        parent: -1,
        layout: layout.to_owned(),
        min_rank: 1,
        is_visible: true,
        is_enabled: true,
        ..StoredPage::default()
    };
    let offer = |id: i32, page: i32, credits: i32| StoredOffer {
        id,
        page,
        credits,
        amount: 1,
        ..StoredOffer::default()
    };
    tables.assortment = Assortment {
        pages: vec![page(4, LAYOUT), page(5, "default_3x3")],
        offers: vec![offer(9, 4, 10), offer(10, 5, 10), offer(11, 4, 101)],
        ..Assortment::default()
    };
    tables.words = vec![Word {
        text: "darn".to_owned(),
        replacement: "bobba".to_owned(),
        ..Word::default()
    }];
    for user in [1, 2] {
        with(tables, user, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 100)]);
        });
    }
}

fn house() -> House {
    let mut house = World::house();
    house.navigator.events = vec![EventCategory {
        id: 1,
        caption: "Party".to_owned(),
        is_visible: true,
    }];
    house.events = EventCare {
        badge: "RADZZ".to_owned(),
        tells_friends: true,
    };
    house
}

fn on_for(seconds: i64) -> RoomEvent {
    RoomEvent {
        title: "Quiz".to_owned(),
        text: "Come".to_owned(),
        since: now(),
        until: now() + seconds,
        category: 1,
    }
}

struct Order {
    page: i32,
    offer: i32,
    room: i32,
    category: i32,
}

const ORDER: Order = Order {
    page: 4,
    offer: 9,
    room: 1,
    category: 1,
};

async fn buy(client: &mut Client, order: Order, title: &str) {
    // The same is not heard twice within so long.
    tokio::time::sleep(Duration::from_millis(260)).await;
    client
        .say(777, |body| {
            body.write_i32(order.page);
            body.write_i32(order.offer);
            body.write_i32(order.room);
            body.write_string(title).unwrap();
            body.write_bool(false);
            body.write_string("All welcome").unwrap();
            body.write_i32(order.category);
        })
        .await;
}

async fn change(client: &mut Client, room: i32, title: &str, text: &str) {
    client.breathe().await;
    client
        .say(3991, |body| {
            body.write_i32(room);
            body.write_string(title).unwrap();
            body.write_string(text).unwrap();
        })
        .await;
}

async fn end(client: &mut Client, room: i32) {
    client.say(2725, |body| body.write_i32(room)).await;
}

/// What the next packet about an event says: where it is, its title and text, and how many minutes are left.
async fn event(client: &mut Client) -> (i32, String, String, i32) {
    let packet = client.until(EVENT).await;
    let mut body = PacketReader::new(&packet);
    let room = body.read_i32().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap();
    body.read_i32().unwrap();
    body.read_i32().unwrap();
    let title = body.read_string().unwrap().into_owned();
    let text = body.read_string().unwrap().into_owned();
    body.read_i32().unwrap();
    (room, title, text, body.read_i32().unwrap())
}

async fn why_not(client: &mut Client) -> i32 {
    let packet = client.until(MAY_NOT).await;
    let mut body = PacketReader::new(&packet);
    assert!(!body.read_bool().unwrap());
    body.read_i32().unwrap()
}

#[tokio::test]
async fn an_event_that_is_bought_is_seen_by_whoever_is_there() {
    let world = World::open(house(), hotel).await;
    let [mut one, mut two] = together(&world).await;
    one.so_far().await;
    two.so_far().await;
    buy(&mut one, ORDER, "  A darn party").await;
    let worded = one.until(WORDED).await;
    let mut worded = PacketReader::new(&worded);
    assert_eq!(worded.read_i32().unwrap(), 0);
    assert_eq!(worded.read_string().unwrap(), "A bobba party");
    one.until(BOUGHT).await;
    let begun = (1, "A bobba party".to_owned(), "All welcome".to_owned(), 120);
    assert_eq!(event(&mut one).await, begun);
    assert_eq!(event(&mut two).await, begun);
    one.until(NEW_BADGE).await;
    world.change(|tables| {
        let hosted = &tables.hosted[0];
        assert_eq!((hosted.credits, hosted.lasts), (10, LASTS));
        assert_eq!(hosted.badge.as_deref(), Some("RADZZ"));
    });

    // The next one makes it last longer, whatever is said of it.
    one.so_far().await;
    buy(&mut one, ORDER, "darn").await;
    assert!(!one.before(EVENT).await.contains(&WORDED));
    let longer = event(&mut two).await;
    assert_eq!(longer.1, "A bobba party");
    // A minute counts for as long as all of it is left.
    assert!((239..=240).contains(&longer.3), "{}", longer.3);
}

#[tokio::test]
async fn whoever_gets_no_event_is_told_why() {
    let world = World::open(house(), hotel).await;
    let mut two = world.log_in(2).await;
    two.so_far().await;
    for (order, told) in [
        (
            Order {
                category: 2,
                ..ORDER
            },
            FAILED,
        ),
        (Order { page: 5, ..ORDER }, FORBIDDEN),
        (Order { page: 6, ..ORDER }, FORBIDDEN),
        (Order { offer: 10, ..ORDER }, FAILED),
        (Order { offer: 11, ..ORDER }, TOO_POOR),
        // It is somebody else's room.
        (ORDER, FAILED),
        (Order { room: 77, ..ORDER }, FAILED),
    ] {
        buy(&mut two, order, "Party").await;
        assert_eq!(two.hear(1).await, [told]);
    }
    world.change(|tables| assert_eq!(tables.hosted, []));
}

#[tokio::test]
async fn an_event_is_changed_by_whoever_the_room_is_of() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.rooms.get_mut(&1).unwrap().event = Some(on_for(3600));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    one.so_far().await;
    two.so_far().await;
    change(&mut two, 1, "Mine", "").await;
    assert_eq!(why_not(&mut two).await, 2);
    change(&mut one, 2, "Mine", "").await;
    assert_eq!(why_not(&mut one).await, 1, "nobody is there");
    change(&mut one, 1, " ", "Bring cake").await;
    let (_, title, text, _) = event(&mut two).await;
    assert_eq!((title.as_str(), text.as_str()), ("Quiz", "Bring cake"));
    world
        .wait_for(|tables| {
            let event = tables.rooms[&1].event.as_ref().unwrap();
            event.text == "Bring cake"
        })
        .await;
}

#[tokio::test]
async fn an_event_is_ended_by_whoever_the_room_is_of() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.rooms.get_mut(&1).unwrap().event = Some(on_for(3600));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    one.so_far().await;
    two.so_far().await;
    end(&mut two, 1).await;
    assert!(!two.so_far().await.contains(&OVER));
    end(&mut one, 1).await;
    one.until(OVER).await;
    two.until(OVER).await;
    world.wait_for(|tables| tables.events_over == [1]).await;
    // There is nothing left to change.
    change(&mut one, 1, "Again", "").await;
    one.until(OVER).await;
    assert!(!two.so_far().await.contains(&OVER));
}

#[tokio::test]
async fn an_event_is_over_when_its_time_is_up() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.rooms.get_mut(&1).unwrap().event = Some(on_for(3));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.ask_for_room(1, "").await;
    assert_eq!(event(&mut one).await.1, "Quiz", "it is told at the door");
    one.say(2300, |_| {}).await;
    one.until(OVER).await;
    world.wait_for(|tables| tables.events_over == [1]).await;
}

#[tokio::test]
async fn somebody_can_have_one_where_none_is_on() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.rooms.insert(3, sample::room(3));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut places = async || {
        one.say(1075, |_| {}).await;
        let packet = one.until(PLACES).await;
        let mut body = PacketReader::new(&packet);
        assert!(body.read_bool().unwrap());
        let count = body.read_i32().unwrap();
        let rooms: Vec<i32> = (0..count)
            .map(|_| {
                let room = body.read_i32().unwrap();
                body.read_string().unwrap();
                assert!(body.read_bool().unwrap());
                room
            })
            .collect();
        rooms
    };
    assert_eq!(places().await, [1, 3]);
    let ad = json!({"user_id": 1, "room_id": 1, "title": "Party", "category_id": 1});
    assert_eq!(world.order("giveroomad", ad).await.0, 0);
    assert_eq!(places().await, [3]);
}

#[tokio::test]
async fn friends_hear_of_an_event_from_a_website() {
    let world = World::open(house(), |tables| {
        people(&[(1, &[2]), (2, &[1])], nothing)(tables);
        hotel(tables);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    one.so_far().await;
    two.so_far().await;
    let ad = |amount: i32| json!({"user_id": 1, "room_id": 1, "title": "Party", "category_id": 1, "amount": amount});
    assert_eq!(world.order("giveroomad", ad(3)).await.0, 0);
    let heard = two.until(ACTIVITY).await;
    assert!(heard.ends_with(b"Party"));
    one.until(NEW_BADGE).await;
    one.go_to(1).await;
    world.change(|tables| {
        assert_eq!(
            (tables.hosted[0].lasts, tables.hosted[0].credits),
            (3 * LASTS, 0)
        );
    });
    let answer = world.order("giveroomad", ad(13)).await;
    assert_eq!(answer, (1, "amount exceeds rcon grant ceiling".to_owned()));
}
