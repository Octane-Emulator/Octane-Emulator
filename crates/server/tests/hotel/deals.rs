//! The deal the hotel holds out to everybody.

use std::time::Duration;

use octane_game::Goal;
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::furniture::{Article, Sort};
use octane_server::purse::{Currency, Purse};
use octane_server::sample;
use octane_server::shop::{Assortment, Deal, Dealings, ShopCare, StoredOffer, StoredPage};

use crate::memory::Tables;
use crate::people::{NOTICE, grant, line, now, rooms, talk, with};
use crate::quests::{on, quest};
use crate::world::{Client, World, number};

const DEAL: u16 = 119;
const ALERT: u16 = 3801;
const TRACKED: u16 = 230;
const BOUGHT: u16 = 869;
const NO_DEAL: u16 = 1237;
const FAILED: u16 = 1404;
const NOTES: u16 = 2035;
const NEW_THINGS: u16 = 2103;
const CHANGED: u16 = 2275;
const OUT_OF_DATE: u16 = 3151;
const CREDITS: u16 = 3475;
const TOO_POOR: u16 = 3914;

/// A deal of ten credits and one of something else, five times each, for a chair of three credits.
/// The second is over, and the third is for a badge. The fourth is not cheap.
fn deals(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![
        sample::article(1),
        Article {
            sort: Sort::Badge,
            ..sample::article(2)
        },
    ];
    let offer = |id: i32| StoredOffer {
        id,
        contents: id.to_string(),
        page: 1,
        name: format!("offer {id}"),
        credits: 3,
        amount: 1,
        ..StoredOffer::default()
    };
    let deal = |id: i32, offer, left, credits| Deal {
        id,
        code: format!("deal_{id}"),
        title: format!("Deal {id}"),
        description: "What there is to say of it, and more".to_owned(),
        ends: now() + left,
        credits,
        points: 1,
        currency: 5,
        most: 5,
        offer,
        ..Deal::default()
    };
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
        offers: vec![offer(1), offer(2)],
        deals: vec![
            deal(1, 1, 1000, 10),
            deal(2, 1, -5, 10),
            deal(3, 2, 1000, 10),
            deal(4, 1, 1000, 90),
        ],
        ..Assortment::default()
    };
    for user in 1..=2 {
        for (currency, much) in [(-1, 100), (5, 50)] {
            tables.money.insert((user, currency), much);
        }
        with(tables, user, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 100), (Currency::new(5), 50)]);
        });
    }
}

fn holding_out(deal: i32) -> House {
    House {
        shop: ShopCare {
            pause: 0,
            deal,
            ..ShopCare::default()
        },
        ..World::house()
    }
}

async fn take(client: &mut Client, deal: i32, times: i32) {
    // The same is not heard twice within so long.
    tokio::time::sleep(Duration::from_millis(1100)).await;
    client
        .say(1826, |body| {
            body.write_i32(deal);
            body.write_i32(times);
        })
        .await;
}

/// How the window was left, which deal is in it and how often somebody may still have it.
fn shown(body: &[u8]) -> (i32, i32, i32) {
    let mut body = PacketReader::new(body);
    let (state, deal) = (body.read_i32().unwrap(), body.read_i32().unwrap());
    let _codes = (body.read_string().unwrap(), body.read_string().unwrap());
    for _ in 0..3 {
        body.read_i32().unwrap();
    }
    (state, deal, body.read_i32().unwrap())
}

#[tokio::test]
async fn somebody_takes_a_deal_as_often_as_they_may() {
    let world = World::open(holding_out(1), |tables| {
        deals(tables);
        tables.quests.all = vec![quest(1, "shop", Goal::BuyFurniture, 9)];
        on(tables, 1, 1, 0);
    })
    .await;
    let mut one = world.log_in(1).await;
    assert_eq!(shown(&one.until(DEAL).await), (0, 1, 5));
    take(&mut one, 1, 3).await;
    let each = [NEW_THINGS, BOUGHT, OUT_OF_DATE, TRACKED];
    assert_eq!(
        one.hear(14).await,
        [&[CREDITS, CHANGED], &each[..], &each, &each].concat()
    );
    world.change(|tables| {
        assert_eq!((tables.has(1, -1), tables.has(1, 5)), (70, 47));
        assert_eq!(tables.furniture.len(), 3);
    });
    // It is written down after the clients have been told, so it may not be there at all yet.
    let bought = |tables: &Tables| {
        let pursuit = tables.quests.pursuits.get(&(1, 1));
        pursuit.map_or(0, |pursuit| pursuit.progress)
    };
    world.keeps(bought, 3).await;

    one.say(2041, |body| {
        body.write_i32(1);
        body.write_i32(4);
    })
    .await;
    one.say(2487, |_| {}).await;
    assert_eq!(shown(&one.until(DEAL).await), (4, 1, 2));
    take(&mut one, 1, 99).await;
    assert_eq!(one.hear(10).await[..2], [CREDITS, CHANGED]);
    take(&mut one, 1, 1).await;
    assert_eq!(one.hear(2).await, [DEAL, FAILED]);
    world.change(|tables| {
        assert_eq!(tables.furniture.len(), 5);
        assert_eq!(tables.dealings[&(1, 1)], Dealings { state: 4, had: 5 });
    });
}

#[tokio::test]
async fn only_what_is_held_out_is_sold_at_that_price() {
    let world = World::open(holding_out(4), deals).await;
    let mut one = world.log_in(1).await;
    one.until(DEAL).await;
    take(&mut one, 1, 1).await;
    assert_eq!(one.hear(2).await, [NO_DEAL, FAILED]);
    take(&mut one, 4, 2).await;
    assert_eq!(one.hear(1).await, [TOO_POOR]);

    let world = World::open(holding_out(2), deals).await;
    let mut one = world.log_in(1).await;
    one.say(2487, |_| {}).await;
    assert_eq!(one.until(NO_DEAL).await, [0; 0]);
    take(&mut one, 2, 1).await;
    assert_eq!(one.hear(2).await, [NO_DEAL, FAILED]);

    let world = World::open(holding_out(0), deals).await;
    let mut one = world.log_in(1).await;
    one.say(2487, |_| {}).await;
    let told = one.so_far().await;
    assert!(!told.contains(&DEAL) && !told.contains(&NO_DEAL));
}

#[tokio::test]
async fn nobody_pays_for_what_they_do_not_get() {
    let world = World::open(holding_out(3), deals).await;
    let mut one = world.log_in(1).await;
    one.until(DEAL).await;
    // They can have the badge only once.
    take(&mut one, 3, 3).await;
    one.until(BOUGHT).await;
    assert_eq!(number(&one.until(FAILED).await), 1);
    world.change(|tables| {
        assert_eq!((tables.has(1, -1), tables.has(1, 5)), (90, 49));
        assert_eq!(tables.dealings[&(1, 3)].had, 1);
    });
}

#[tokio::test]
async fn whoever_has_a_lock_on_their_account_pays_nothing() {
    let world = World::open(holding_out(1), |tables| {
        deals(tables);
        with(tables, 1, |account| account.is_safety_locked = true);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.until(DEAL).await;
    take(&mut one, 1, 1).await;
    assert_eq!(one.hear(2).await, [ALERT, FAILED]);
}

#[tokio::test]
async fn another_deal_is_held_out_from_now_on() {
    let world = World::open(holding_out(0), |tables| {
        deals(tables);
        with(tables, 1, |account| grant(account, "cmd_promote_offer"));
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    one.go_to(1).await;
    talk(&mut one, ":promoteoffer 3").await;
    assert_eq!(
        line(&mut one, crate::people::WHISPER).await,
        (
            "The promoted offer has been changed to 3: Deal 3".to_owned(),
            NOTICE
        )
    );
    assert_eq!(shown(&two.until(DEAL).await), (0, 3, 5));
    talk(&mut one, ":promoteoffer INFO").await;
    let list = one.until(NOTES).await;
    let mut list = PacketReader::new(&list);
    assert_eq!(list.read_i32().unwrap(), 5);
    assert_eq!(list.read_string().unwrap(), "All available offers (4):");
    assert_eq!(
        list.read_string().unwrap(),
        "1: Deal 1 What there is to say of i"
    );
    talk(&mut one, ":promoteoffer nothing").await;
    let (text, _) = line(&mut one, crate::people::WHISPER).await;
    assert!(text.starts_with("The offer could not be found."), "{text}");
}
