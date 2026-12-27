//! Rooms that are sold with what is in them.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::bundle::{Sale, Sold};
use polaris_server::furniture::{Article, Sort};
use polaris_server::purse::{Booked, Currency, Purse};
use polaris_server::sample;
use polaris_server::shop::{Assortment, NewBadge, ShopCare, StoredOffer, StoredPage};

use crate::memory::Tables;
use crate::people::{NOTICE, WHISPER, grant, line, rooms, talk, with};
use crate::world::{Client, World};

const MAY_CREATE: u16 = 378;
const OPENED: u16 = 804;
const BOUGHT: u16 = 869;
const FAILED: u16 = 1404;
const BUBBLE: u16 = 1992;
const CHANGED: u16 = 2275;
const NEW_BADGE: u16 = 2493;
const CREDITS: u16 = 3475;
const FORBIDDEN: u16 = 3770;
const TOO_POOR: u16 = 3914;

/// Page 4 is for room 2, with a badge besides, for ten credits and one of something else.
fn sold(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![
        sample::article(1),
        Article {
            sort: Sort::Badge,
            ..sample::article(2)
        },
    ];
    tables.assortment = Assortment {
        pages: vec![StoredPage {
            id: 4,
            parent: -1,
            layout: "room_bundle".to_owned(),
            room: 2,
            min_rank: 1,
            is_visible: true,
            is_enabled: true,
            ..StoredPage::default()
        }],
        offers: vec![StoredOffer {
            id: 9,
            page: 4,
            name: "room_bundle".to_owned(),
            contents: "2:1;".to_owned(),
            details: "2".to_owned(),
            credits: 10,
            points: 1,
            currency: 5,
            amount: 1,
            ..StoredOffer::default()
        }],
        ..Assortment::default()
    };
    with(tables, 1, |account| {
        account.purse = Purse::new([(Currency::CREDITS, 100), (Currency::new(5), 50)]);
    });
}

fn house() -> House {
    House {
        shop: ShopCare {
            pause: 0,
            rooms_have_bots: true,
            ..ShopCare::default()
        },
        ..World::house()
    }
}

async fn buy(client: &mut Client) {
    // The same is not heard twice within so long.
    tokio::time::sleep(Duration::from_millis(260)).await;
    client
        .say(3492, |body| {
            body.write_i32(4);
            body.write_i32(9);
            body.write_string("").unwrap();
            body.write_i32(1);
        })
        .await;
}

async fn open(client: &mut Client, page: i32) -> Vec<u8> {
    client
        .say(412, |body| {
            body.write_i32(page);
            body.write_i32(-1);
            body.write_string("NORMAL").unwrap();
        })
        .await;
    client.until(OPENED).await
}

fn mentions(body: &[u8], text: &str) -> bool {
    body.windows(text.len()).any(|part| part == text.as_bytes())
}

#[tokio::test]
async fn somebody_buys_a_room_with_the_badge_that_comes_with_it() {
    let world = World::open(house(), |tables| {
        sold(tables);
        let booked = |after| Booked { after, line: 1 };
        tables.sold = Some(Sold::Done {
            room: 77,
            name: "Like it".to_owned(),
            paid: vec![
                (Currency::CREDITS, -10, booked(90)),
                (Currency::new(5), -1, booked(49)),
            ],
            badges: vec![NewBadge {
                id: 3,
                code: "NEW".to_owned(),
                owners: 1,
            }],
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    buy(&mut one).await;
    assert_eq!(one.hear(2).await, [CREDITS, CHANGED]);
    let bubble = one.until(BUBBLE).await;
    let mut bubble = PacketReader::new(&bubble);
    assert_eq!(bubble.read_string().unwrap(), "purchasing.room");
    assert_eq!(one.hear(3).await, [BOUGHT, NEW_BADGE, BUBBLE]);
    world.change(|tables| {
        assert_eq!(
            tables.sales,
            [Sale {
                user: 1,
                name: "user-1".to_owned(),
                room: 2,
                most: 50,
                credits: 10,
                points: 1,
                currency: Currency::new(5),
                is_spared_credits: false,
                is_spared_points: false,
                has_bots: true,
                badges: vec![sample::article(2).definition.name.clone()],
            }]
        );
    });
}

#[tokio::test]
async fn whoever_gets_no_room_is_told_why() {
    let world = World::open(house(), sold).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    for (sold, told) in [
        (Sold::TooMany(50), &[MAY_CREATE, BOUGHT][..]),
        (Sold::TooPoor, &[FORBIDDEN]),
        (Sold::NoRoom, &[FAILED]),
    ] {
        world.change(|tables| tables.sold = Some(sold));
        buy(&mut one).await;
        assert_eq!(one.hear(told.len()).await, told);
    }
    let mut two = world.log_in(2).await;
    two.so_far().await;
    buy(&mut two).await;
    assert_eq!(two.hear(1).await, [TOO_POOR]);
    world.change(|tables| assert_eq!(tables.sales.len(), 3));
}

#[tokio::test]
async fn a_page_says_what_is_in_the_room_when_it_is_opened() {
    let world = World::open(house(), |tables| {
        sold(tables);
        tables.inside.insert(2, vec![(1, 3)]);
    })
    .await;
    let mut one = world.log_in(1).await;
    assert!(mentions(&open(&mut one, 4).await, "1:3;2:1;"));
    world.change(|tables| tables.inside.insert(2, vec![(1, 5)]));
    assert!(mentions(&open(&mut one, 4).await, "1:5;2:1;"));
}

#[tokio::test]
async fn staff_put_up_the_room_they_are_in_for_sale_once() {
    let world = World::open(house(), |tables| {
        sold(tables);
        with(tables, 1, |account| grant(account, "cmd_bundle"));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let usage = "Proper usage is :bundle <parent_id> <credits> <points> <points_type>";
    let done = "Roombundle succesfully created with page id 70";
    let again = "Whoops! Looks like this room is already on sale.";
    for (typed, answer) in [
        (":bundle -1 5 0", usage),
        (":bundle -1 -5 0 0", usage),
        (":bundle -1 5 0 0", done),
        (":bundle -1 5 0 0", again),
    ] {
        talk(&mut one, typed).await;
        let told = line(&mut one, WHISPER).await;
        assert_eq!(told, (answer.to_owned(), NOTICE), "{typed}");
    }
    open(&mut one, 70).await;
}
