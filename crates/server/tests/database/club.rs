//! The club and codes, in the database.

use polaris_server::club::{Bill, Club, Joined, Joining, Limits, Sort};
use polaris_server::purse::Currency;
use polaris_server::shop::{Good, Order, Way};
use polaris_server::store::Store;
use polaris_server::voucher::{Redeemed, Redemption, Validity};

use crate::fixture::Fixture;

const PEOPLE: &str = "\
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) VALUES
    (1, 'one', '', 0, '', '', 100), (2, 'two', '', 0, '', '', 1);
INSERT INTO users_settings (user_id, max_friends, max_rooms) VALUES (1, 300, 50), (2, 300, 50);
INSERT INTO users_currency (user_id, type, amount) VALUES (1, 5, 10);
INSERT INTO users_subscriptions (user_id, subscription_type, timestamp_start, duration, active) VALUES
    (1, 'HABBO_CLUB', 100, 200, 1), (1, 'BUILDERS_CLUB', 100, 5000, 1);
INSERT INTO items_base (id, sprite_id, item_name, public_name, type) VALUES (1, 1, 'chair', 'Chair', 's');
INSERT INTO catalog_club_offers (id, enabled, name, days, credits, points, points_type, type, deal, giftable) VALUES
    (1, '1', 'month', 31, 50, 5, 5, 'VIP', '0', '1'), (2, '0', 'off', 31, 50, 5, 5, 'HC', '0', '0'),
    (3, '1', 'more', 60, 50, 5, 5, 'BUILDERS_CLUB_ADDON', '1', '0');
INSERT INTO vouchers (id, code, credits, points, points_type, catalog_item_id, amount, `limit`) VALUES
    (1, 'CODE', 7, 3, 5, 0, 2, 1), (2, 'CHAIR', 0, 0, 0, 1, 0, -1);";

fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

const IN_CLUB: Limits = Limits {
    friends: 1100,
    rooms: 75,
};

/// A column of what is in a table, in the order of another.
fn column(hotel: &Fixture, column: &str, order: &str, table: &str) -> String {
    hotel.ask(&format!(
        "SELECT COALESCE(GROUP_CONCAT({column} ORDER BY {order}), '') FROM {table}"
    ))
}

fn joining(user: i32, now: i64) -> Joining {
    Joining {
        user,
        club: Club::Habbo,
        bill: Bill {
            days: 1,
            seconds: 86_400,
            credits: 40,
            points: 2,
            currency: Currency::new(5),
        },
        is_spared: (false, false),
        limits: IN_CLUB,
        now,
    }
}

#[test]
fn what_the_clubs_offer_is_read() {
    let Some(hotel) = hotel() else { return };
    let plans = hotel.store.assortment().unwrap().plans;
    let read: Vec<_> = plans
        .iter()
        .map(|plan| (plan.id, plan.sort, plan.is_a_deal, plan.is_giftable))
        .collect();
    assert_eq!(
        read,
        [
            (1, Sort::Vip, false, true),
            (3, Sort::MoreFurniture, true, false)
        ]
    );
}

#[test]
fn whoever_is_in_the_club_stays_longer_and_whoever_is_not_comes_in() {
    let Some(hotel) = hotel() else { return };
    let Joined::Done {
        membership, is_new, ..
    } = hotel.store.join_club(&joining(1, 200)).unwrap()
    else {
        panic!("they have the money");
    };
    assert!(!is_new);
    assert_eq!((membership.since, membership.until), (100, 300 + 86_400));

    // By then that is over as well.
    let Joined::Done {
        membership, is_new, ..
    } = hotel.store.join_club(&joining(1, 1_000_000)).unwrap()
    else {
        panic!("they have the money");
    };
    assert!(is_new);
    assert_eq!(membership.until, 1_086_400);
    assert_eq!(membership.before, 86_600);
    assert_eq!(
        column(&hotel, "max_friends", "user_id", "users_settings"),
        "1100,300"
    );
    assert_eq!(column(&hotel, "credits", "id", "users"), "20,1");

    assert_eq!(
        hotel.store.join_club(&joining(2, 200)).unwrap(),
        Joined::TooPoor
    );
    assert_eq!(
        column(&hotel, "user_id", "id", "users_subscriptions"),
        "1,1,1"
    );
}

#[test]
fn whoever_is_out_of_the_club_is_written_down_as_that() {
    let Some(hotel) = hotel() else { return };
    let usual = Limits {
        friends: 300,
        rooms: 50,
    };
    hotel.run("UPDATE users_settings SET max_friends = 1100, max_rooms = 75");
    hotel.store.leave_club(1, usual, 299).unwrap();
    let friends = || column(&hotel, "max_friends", "user_id", "users_settings");
    assert_eq!(friends(), "1100,1100", "not yet");
    hotel.store.leave_club(1, usual, 300).unwrap();
    assert_eq!(friends(), "300,1100");
    assert_eq!(
        column(&hotel, "active", "id", "users_subscriptions"),
        "0,1",
        "that they are a builder stays"
    );
}

#[test]
fn a_code_is_counted_and_thrown_away_at_last() {
    let Some(hotel) = hotel() else { return };
    assert_eq!(hotel.store.voucher("code", 1).unwrap(), None, "capitals");
    let (voucher, validity) = hotel.store.voucher("CODE", 1).unwrap().unwrap();
    assert_eq!(validity, Validity::Good);
    let fauna = hotel.store.fauna().unwrap();
    let take = |user| {
        let redemption = Redemption {
            voucher: voucher.clone(),
            user,
            order: None,
            now: 1000,
        };
        hotel.store.take_voucher(&redemption, &fauna).unwrap()
    };
    let Redeemed::Done { given, .. } = take(1) else {
        panic!("it is good");
    };
    let given: Vec<_> = given.iter().map(|(c, much, _)| (c.get(), *much)).collect();
    assert_eq!(given, [(5, 3), (-1, 7)]);
    assert_eq!(take(1), Redeemed::Not(Validity::EnoughForThem));
    let (_, validity) = hotel.store.voucher("CODE", 1).unwrap().unwrap();
    assert_eq!(validity, Validity::EnoughForThem);
    assert!(matches!(take(2), Redeemed::Done { .. }));
    assert_eq!(take(2), Redeemed::Not(Validity::UsedUp));
    assert_eq!(column(&hotel, "id", "id", "vouchers"), "2");
    assert_eq!(column(&hotel, "credits", "id", "users"), "107,8");
}

#[test]
fn a_code_for_what_cannot_be_had_stays_good() {
    let Some(hotel) = hotel() else { return };
    let (voucher, _) = hotel.store.voucher("CHAIR", 1).unwrap().unwrap();
    let fauna = hotel.store.fauna().unwrap();
    let mut redemption = Redemption {
        voucher,
        user: 1,
        order: Some(Order {
            user: 1,
            offer: 1,
            name: "a chair".to_owned(),
            amount: 1,
            way: Way::Furniture,
            goods: vec![Good::Furniture {
                article: 1,
                state: String::new(),
                badge: None,
                is_pair: false,
                is_hopper: false,
            }],
            is_single: true,
            credits: 5000,
            points: 0,
            currency: Currency::new(5),
            is_spared: (false, false),
            is_free: true,
            edition: None,
            daily: Some((0, 0)),
            rented_until: None,
            bubble: 0,
            now: 1000,
        }),
        now: 1000,
    };
    let refused = hotel.store.take_voucher(&redemption, &fauna).unwrap();
    assert!(matches!(refused, Redeemed::Refused(_)));
    assert_eq!(column(&hotel, "user_id", "id", "voucher_history"), "");

    if let Some(order) = &mut redemption.order {
        order.daily = None;
    }
    let Redeemed::Done { receipt, given } = hotel.store.take_voucher(&redemption, &fauna).unwrap()
    else {
        panic!("it can be had");
    };
    assert_eq!((receipt.furniture.len(), given.len()), (1, 0));
    assert_eq!(column(&hotel, "credits", "id", "users"), "100,1");
}
