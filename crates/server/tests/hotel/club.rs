//! The club, and codes that stand for something.

use std::time::Duration;

use octane_server::House;
use octane_server::club::payday::Payday;
use octane_server::club::{Choice, ClubCare, Limits, Membership, Plan, Sort};
use octane_server::purse::{Currency, Purse};
use octane_server::sample;
use octane_server::shop::{Assortment, ShopCare, StoredOffer, StoredPage};
use octane_server::voucher::Voucher;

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
const SAFETY: u16 = 1243;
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
        first: Some(now() - 40 * DAY),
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
        (3, 1, FAILED),
        (2, 2, UNAVAILABLE),
        // This is for those whose time is nearly over, and not here.
        (2, 4, FAILED),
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
    tokio::time::sleep(Duration::from_millis(10)).await;
    one.say(352, |_| {}).await;
    assert_eq!(number(&one.until(EXTENSION).await), 4);
    // Nobody whose time is not nearly over hears of it, but whoever asks for it does.
    two.say(2462, |_| {}).await;
    two.say(352, |_| {}).await;
    // The cheapest of the usual offers, for they could not have the other.
    assert_eq!(number(&two.until(EXTENSION).await), 2);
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
    // It is written down while they hear of it.
    world
        .wait_for(|tables| !tables.left_the_club.is_empty())
        .await;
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

const ALERT: u16 = 3801;
const GIFTS: u16 = 619;
const GIFT_TAKEN: u16 = 659;
const LEVELS: u16 = 2501;
const INVITATIONS: u16 = 1937;
const TRACKS: u16 = 2327;
const TRACK_TEXTS: u16 = 10109;
const GIFTS_WAIT: u16 = 2188;
const CENTRE: u16 = 3277;

/// A hotel whose club pays people, for the first time at `next`.
fn paying(next: i64) -> House {
    House {
        payday: Payday {
            is_held: true,
            next: Some(next),
            every: "1 week".to_owned(),
            currency: "credits".to_owned(),
            percent: 10,
            for_staying: vec![(30, 5)],
            ..World::house().payday
        },
        ..quick()
    }
}

/// User 1 is in the club for forty days, and has two gifts coming.
fn with_gifts(tables: &mut Tables) {
    shop(tables);
    let gift = |id: i32, name: &str, after: &str| StoredOffer {
        id,
        contents: "1".to_owned(),
        page: 4,
        name: name.to_owned(),
        details: after.to_owned(),
        amount: 1,
        ..StoredOffer::default()
    };
    tables.assortment.pages.push(page(4, "club_gift"));
    let offers = &mut tables.assortment.offers;
    offers.push(gift(41, "early", "31"));
    offers.push(gift(42, "late", "62"));
    with(tables, 1, |one| {
        one.club = member_for(300 * DAY);
        // In the middle of a day, so that it is the same day a moment later.
        one.club.since += 12 * 3600;
    });
}

async fn choose(client: &mut Client, name: &str) {
    client
        .say(2276, |body| body.write_string(name).unwrap())
        .await;
}

#[tokio::test]
async fn whoever_is_in_the_club_chooses_a_gift_a_month() {
    let world = World::open(quick(), with_gifts).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    one.say(487, |_| {}).await;
    let gifts = one.until(GIFTS).await;
    assert_eq!(gifts[..12], [0, 0, 0, 22, 0, 0, 0, 2, 0, 0, 0, 2]);
    for name in ["", "late", "neither"] {
        choose(&mut one, name).await;
        assert_eq!(one.hear(1).await, [FAILED], "{name}");
    }
    for _ in 0..2 {
        choose(&mut one, "EARLY").await;
        assert_eq!(
            one.hear(4).await,
            [NEW_THINGS, GIFT_TAKEN, OUT_OF_DATE, GIFTS]
        );
    }
    choose(&mut one, "early").await;
    assert_eq!(one.hear(1).await, [FAILED], "there were two");
    let mut two = world.log_in(2).await;
    two.so_far().await;
    choose(&mut two, "early").await;
    assert_eq!(two.hear(1).await, [FAILED], "they are in no club");
    assert_eq!(world.change(|tables| tables.club_gifts.len()), 2);
}

#[tokio::test]
async fn two_wishes_at_once_are_not_two_gifts() {
    let world = World::open(quick(), |tables| {
        with_gifts(tables);
        with(tables, 1, |one| one.club.since = now() - 31 * DAY + 60);
        with(tables, 1, |one| one.club.before = DAY);
        tables.club_gifts.push(Choice {
            user: 1,
            offer: 41,
            name: "early".to_owned(),
            articles: vec![1],
            gifts: 1,
            now: 0,
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    choose(&mut one, "early").await;
    choose(&mut one, "early").await;
    one.until(FAILED).await;
    assert_eq!(world.change(|tables| tables.club_gifts.len()), 2);
}

#[tokio::test]
async fn people_are_paid_on_payday() {
    let world = World::open(paying(now() + 2), |tables| {
        with_gifts(tables);
        for user in [1, 3] {
            tables.memberships.insert(user, member_for(300 * DAY));
        }
        tables.spent.insert(1, 59);
    })
    .await;
    let mut one = world.let_in(1).await;
    let heard = [GIFTS_WAIT, LEVELS, SAFETY, TRACK_TEXTS, TRACKS, INVITATIONS];
    assert_eq!(one.hear(6).await, heard);
    one.say(869, |_| {}).await;
    let centre = one.until(CENTRE).await;
    assert_eq!(
        centre[centre.len() - 16..centre.len() - 4],
        [0, 0, 0, 59, 0, 0, 0, 5, 0, 0, 0, 5]
    );
    assert_eq!(one.hear(2).await, [CREDITS, ALERT]);
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 110);
    // It is not payday again until the next.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(one.so_far().await, [0; 0]);
    let owed = world.change(|tables| tables.owed.clone());
    assert_eq!(owed, [(3, 5, "credits".to_owned())]);

    // Whoever was not in the hotel is paid when they come.
    let mut three = world.log_in(3).await;
    assert_eq!(three.hear(2).await, [CREDITS, ALERT]);
    assert_eq!(world.change(|tables| tables.money[&(3, -1)]), 105);
}

#[tokio::test]
async fn paydays_that_nobody_held_are_not_made_up_for() {
    let world = World::open(paying(now() - 100 * DAY), |tables| {
        shop(tables);
        tables.memberships.insert(1, member_for(300 * DAY));
        with(tables, 1, |one| one.club = member_for(300 * DAY));
    })
    .await;
    let _one = world.log_in(1).await;
    tokio::time::sleep(Duration::from_millis(3500)).await;
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 105, "once");
    let next = world.change(|tables| tables.next_payday.clone());
    let next = Payday::read(&next, "UTC").unwrap();
    assert!((now()..now() + 7 * DAY).contains(&next));
}

#[tokio::test]
async fn whoever_is_out_of_the_club_is_not_told_to_choose_a_gift() {
    let world = World::open(paying(now() + 7 * DAY), |tables| {
        with_gifts(tables);
        with(tables, 1, |one| one.club = member_for(-DAY));
    })
    .await;
    let mut one = world.let_in(1).await;
    let mut heard = one.hear(5).await;
    heard.extend(one.so_far().await);
    assert!(!heard.contains(&GIFTS_WAIT), "{heard:?}");
}

#[tokio::test]
async fn there_is_no_payday_without_a_next_one() {
    let mut house = paying(now() - 10);
    house.payday.every = "sometimes".to_owned();
    let world = World::open(house, |tables| {
        shop(tables);
        tables.memberships.insert(1, member_for(300 * DAY));
    })
    .await;
    let mut one = world.log_in(1).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(one.so_far().await, [0; 0]);
    assert_eq!(world.change(|tables| tables.next_payday.clone()), "");
}
