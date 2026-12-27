//! The club, and codes that stand for something.

use std::time::Duration;

use polaris_server::House;
use polaris_server::club::{ClubCare, Limits, Membership, Plan, Sort};
use polaris_server::purse::{Currency, Purse};
use polaris_server::sample;
use polaris_server::shop::{Assortment, ShopCare, StoredOffer, StoredPage};
use polaris_server::voucher::Voucher;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const CODE_REFUSED: u16 = 714;
const BOUGHT: u16 = 869;
const NOTE: u16 = 934;
const STANDING: u16 = 954;
const PERMISSIONS: u16 = 411;
const FAILED: u16 = 1404;
const NEW_THINGS: u16 = 2103;
const CHANGED: u16 = 2275;
const PLANS: u16 = 2405;
const OUT_OF_DATE: u16 = 3151;
const TAKEN: u16 = 3336;
const CREDITS: u16 = 3475;
const UNAVAILABLE: u16 = 3770;
const TOO_POOR: u16 = 3914;
const EXTENSION: u16 = 3964;

const DAY: i64 = 86_400;

fn page(id: i32, layout: &str) -> StoredPage {
    StoredPage {
        id,
        parent: -1,
        layout: layout.to_owned(),
        min_rank: 1,
        is_visible: true,
        is_enabled: true,
        ..StoredPage::default()
    }
}

fn plan(id: i32, days: i32, credits: i32, sort: Sort) -> Plan {
    Plan {
        id,
        name: format!("plan {id}"),
        days,
        credits,
        points: 5,
        currency: 5,
        sort,
        ..Plan::default()
    }
}

fn voucher(id: i32, code: &str) -> Voucher {
    Voucher {
        id,
        code: code.to_owned(),
        credits: 7,
        points: 3,
        currency: 5,
        times: 2,
        times_each: 1,
        ..Voucher::default()
    }
}

fn shop(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![sample::article(1)];
    let offer = |id: i32, is_for_the_club| StoredOffer {
        id,
        contents: "1".to_owned(),
        page: 1,
        name: format!("offer {id}"),
        credits: 1000,
        amount: 1,
        is_for_the_club,
        ..StoredOffer::default()
    };
    tables.assortment = Assortment {
        pages: vec![
            page(1, "default_3x3"),
            page(2, "vip_buy"),
            page(3, "builders_club_frontpage"),
        ],
        offers: vec![offer(1, false), offer(2, true)],
        plans: vec![
            plan(1, 31, 20, Sort::Vip),
            plan(2, 0, 1, Sort::Vip),
            plan(3, 31, 1, Sort::Builders),
            Plan {
                is_a_deal: true,
                ..plan(4, 31, 10, Sort::Vip)
            },
        ],
        ..Assortment::default()
    };
    tables.vouchers = vec![
        voucher(1, "MONEY"),
        Voucher {
            offer: 1,
            ..voucher(2, "CHAIR")
        },
        Voucher {
            offer: 2,
            ..voucher(3, "CLUB")
        },
        Voucher {
            offer: 99,
            ..voucher(4, "GONE")
        },
        Voucher {
            credits: i32::MAX,
            ..voucher(5, "RICHES")
        },
    ];
    for user in 1..=4 {
        for (currency, much) in [(-1, 100), (5, 50)] {
            tables.money.insert((user, currency), much);
        }
        with(tables, user, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 100), (Currency::new(5), 50)]);
        });
    }
}

fn quick() -> House {
    House {
        shop: ShopCare {
            pause: 0,
            ..ShopCare::default()
        },
        club: ClubCare {
            deals_within: Some(7),
            looks_every: Some(1),
            ..ClubCare::default()
        },
        ..World::house()
    }
}

fn member_for(seconds: i64) -> Membership {
    Membership {
        since: now() - 40 * DAY,
        until: now() + seconds,
        before: 0,
        is_open: true,
    }
}

async fn buy(client: &mut Client, page: i32, offer: i32, amount: i32) {
    tokio::time::sleep(Duration::from_millis(260)).await;
    client
        .say(3492, |body| {
            body.write_i32(page);
            body.write_i32(offer);
            body.write_string("").unwrap();
            body.write_i32(amount);
        })
        .await;
}

async fn hand_in(client: &mut Client, code: &str) {
    tokio::time::sleep(Duration::from_millis(510)).await;
    client
        .say(339, |body| body.write_string(code).unwrap())
        .await;
}

#[tokio::test]
async fn whoever_pays_is_in_the_club() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    buy(&mut one, 2, 1, 2).await;
    assert_eq!(
        one.hear(7).await,
        [
            CREDITS,
            CHANGED,
            STANDING,
            PERMISSIONS,
            STANDING,
            BOUGHT,
            OUT_OF_DATE
        ]
    );
    let until = world.change(|tables| tables.memberships[&1].until);
    assert!((now() + 62 * DAY - until).abs() < 5);
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 60);
    buy(&mut one, 2, 1, 4).await;
    assert_eq!(one.hear(1).await, [TOO_POOR]);
}

#[tokio::test]
async fn not_everything_on_offer_is_sold() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    for (page, plan, told) in [
        (2, 99, FAILED),
        (2, 3, FAILED),
        (3, 3, FAILED),
        (2, 2, UNAVAILABLE),
    ] {
        buy(&mut one, page, plan, 1).await;
        assert_eq!(one.hear(1).await, [told], "plan {plan}");
    }
}

#[tokio::test]
async fn whoever_is_nearly_out_may_stay_for_less() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        with(tables, 1, |one| one.club = member_for(3 * DAY));
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    one.so_far().await;
    two.so_far().await;
    one.say(2462, |_| {}).await;
    assert_eq!(one.hear(1).await, [EXTENSION]);
    // Nobody whose time is not nearly over hears of it, but whoever asks for it does.
    two.say(2462, |_| {}).await;
    two.say(352, |_| {}).await;
    assert_eq!(two.hear(1).await, [EXTENSION]);
    two.say(3407, |body| body.write_i32(4)).await;
    assert_eq!(two.hear(1).await, [UNAVAILABLE]);

    one.say(3407, |body| body.write_i32(4)).await;
    assert_eq!(one.hear(2).await, [CREDITS, CHANGED]);
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 90);
}

#[tokio::test]
async fn whoever_is_out_of_the_club_hears_of_it() {
    let world = World::open(quick(), |tables| {
        shop(tables);
        with(tables, 1, |one| one.club = member_for(0));
    })
    .await;
    let mut one = world.log_in(1).await;
    one.until(PERMISSIONS).await;
    let left = world.change(|tables| tables.left_the_club.clone());
    let limits = Limits {
        friends: 300,
        rooms: 50,
    };
    assert_eq!(left, [(1, limits)]);
}

#[tokio::test]
async fn a_client_may_ask_after_any_club() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    one.say(3166, |body| body.write_string("BUILDERS_CLUB").unwrap())
        .await;
    one.say(3285, |body| body.write_i32(1)).await;
    let standing = one.until(STANDING).await;
    assert!(standing.starts_with(b"\0\x0dbuilders_club"));
    assert_eq!(number(&one.until(PLANS).await), 2, "no deals, no builders");
}

#[tokio::test]
async fn a_code_is_good_for_money_once() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    hand_in(&mut one, "MONEY").await;
    assert_eq!(one.hear(3).await, [CHANGED, CREDITS, TAKEN]);
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 107);
    hand_in(&mut one, "MONEY").await;
    assert_eq!(one.hear(1).await, [NOTE]);
    for (user, told) in [(2, TAKEN), (3, CODE_REFUSED)] {
        let mut other = world.log_in(user).await;
        other.so_far().await;
        hand_in(&mut other, "MONEY").await;
        other.until(told).await;
    }
    let left = world.change(|tables| tables.vouchers.iter().map(|v| v.id).collect::<Vec<_>>());
    assert_eq!(left, [2, 3, 4, 5], "what is used up is thrown away");
}

#[tokio::test]
async fn a_code_is_good_for_something_in_the_shop() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    hand_in(&mut one, "CHAIR").await;
    assert_eq!(
        one.hear(6).await,
        [NEW_THINGS, BOUGHT, OUT_OF_DATE, CHANGED, CREDITS, TAKEN]
    );
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 107);
}

#[tokio::test]
async fn a_code_that_cannot_be_taken_is_not_used_up() {
    let world = World::open(quick(), shop).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    for (code, told) in [
        ("CLUB", UNAVAILABLE),
        ("GONE", CODE_REFUSED),
        ("RICHES", CODE_REFUSED),
        ("MON EY", CODE_REFUSED),
        ("money", CODE_REFUSED),
    ] {
        hand_in(&mut one, code).await;
        assert_eq!(one.hear(1).await, [told], "{code}");
    }
    assert_eq!(world.change(|tables| tables.handed_in.len()), 0);
}
