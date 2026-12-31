//! The club and codes, in the database.

use octane_server::club::payday::Payday;
use octane_server::club::{Bill, Choice, Club, Joined, Joining, Limits, Sort};
use octane_server::lending::Allotment;
use octane_server::purse::Currency;
use octane_server::shop::{Good, Order, Way};
use octane_server::store::Store;
use octane_server::voucher::{Redeemed, Redemption, Validity};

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
        payer: user,
        club: Club::Habbo,
        bill: Bill {
            days: 1,
            seconds: 86_400,
            credits: 40,
            points: 2,
            currency: Currency::new(5),
        },
        is_spared: (false, false),
        limits: Some(IN_CLUB),
        allotment: Allotment::default(),
        counts_from: 900,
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
fn somebody_is_in_the_club_for_the_money_of_another() {
    let Some(hotel) = hotel() else { return };
    let given = Joining {
        payer: 1,
        limits: None,
        ..joining(2, 200)
    };
    let Joined::Done { is_new, .. } = hotel.store.join_club(&given).unwrap() else {
        panic!("the other has the money");
    };
    assert!(is_new);
    assert_eq!(column(&hotel, "credits", "id", "users"), "60,1");
    assert_eq!(
        column(&hotel, "max_friends", "user_id", "users_settings"),
        "300,300",
        "they were not in the hotel"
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
fn a_code_that_is_used_up_leaves_one_alone_that_differs_only_in_its_capitals() {
    let Some(hotel) = hotel() else { return };
    hotel.run(
        "INSERT INTO vouchers (id, code, credits, amount, `limit`) VALUES (3, 'code', 9, 5, 1);",
    );
    let (voucher, _) = hotel.store.voucher("CODE", 1).unwrap().unwrap();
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
    assert!(matches!(take(1), Redeemed::Done { .. }));
    assert!(matches!(take(2), Redeemed::Done { .. }));
    assert_eq!(take(2), Redeemed::Not(Validity::UsedUp));
    assert_eq!(column(&hotel, "id", "id", "vouchers"), "2,3");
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
                guild: None,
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
            unlocks: Vec::new(),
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

fn payday() -> Payday {
    Payday {
        is_held: true,
        next: Some(2000),
        every: "1 month".to_owned(),
        question: "SELECT SUM(cost_credits) AS `amount_spent` FROM `logs_shop_purchases` \
                   WHERE `user_id` = @user_id AND `timestamp` > @timestamp_start \
                   AND `timestamp` <= @timestamp_end AND `catalog_name` NOT LIKE 'CF_%';"
            .to_owned(),
        currency: "diamonds".to_owned(),
        percent: 10,
        for_staying: vec![(0, 5)],
        begins_anew: false,
        is_fetched: false,
    }
}

#[test]
fn payday_is_written_down_and_paid_once() {
    let Some(hotel) = hotel() else { return };
    hotel.run(
        "UPDATE users_settings SET last_hc_payday = 150;
        INSERT INTO emulator_settings (`key`, `value`)
            VALUES ('subscriptions.hc.payday.next_date', 'today') ON DUPLICATE KEY UPDATE `value` = 'today';
        INSERT INTO logs_shop_purchases (`timestamp`, user_id, catalog_name, cost_credits) VALUES
            (150, 1, 'before', 1000), (151, 1, 'chair', 60), (200, 1, 'CF_5', 500), (201, 2, 'chair', 90)",
    );
    assert_eq!(hotel.store.spent_since_payday(1, &payday()).unwrap(), 60);
    let broken = Payday {
        question: "SELECT nothing FROM nowhere".to_owned(),
        ..payday()
    };
    assert_eq!(hotel.store.spent_since_payday(1, &broken).unwrap(), 0);

    let paid = hotel.store.hold_payday(&payday(), "tomorrow", 250).unwrap();
    assert_eq!(paid, [1], "the other is in no club");
    let line = "CONCAT_WS('/', `timestamp`, hc_streak, total_coins_spent, reward_coins_spent, \
                reward_streak, total_payout, currency, claimed)";
    assert_eq!(
        column(&hotel, line, "id", "logs_hc_payday"),
        "250/0/60/6/5/11/diamonds/0"
    );
    assert_eq!(
        column(&hotel, "last_hc_payday", "user_id", "users_settings"),
        "250,150"
    );
    assert_eq!(
        hotel.ask("SELECT `value` FROM emulator_settings WHERE `key` = 'subscriptions.hc.payday.next_date'"),
        "tomorrow"
    );

    let payments = hotel.store.fetch_paydays(1).unwrap();
    let paid: Vec<_> = payments.iter().map(|payment| payment.amount).collect();
    assert_eq!(paid, [11]);
    assert_eq!(hotel.store.fetch_paydays(1).unwrap(), []);
    assert_eq!(
        hotel.ask("SELECT amount FROM users_currency WHERE user_id = 1 AND type = 5"),
        "21"
    );
}

#[test]
fn what_nobody_can_be_paid_in_is_not_paid_and_not_owed() {
    let Some(hotel) = hotel() else { return };
    let shells = Payday {
        currency: "shells".to_owned(),
        ..payday()
    };
    hotel.store.hold_payday(&shells, "tomorrow", 250).unwrap();
    let payments = hotel.store.fetch_paydays(1).unwrap();
    assert_eq!(payments[0].booked, None);
    assert_eq!(column(&hotel, "claimed", "id", "logs_hc_payday"), "1");
}

#[test]
fn a_gift_is_given_as_often_as_there_is_one() {
    let Some(hotel) = hotel() else { return };
    let choice = Choice {
        user: 1,
        offer: 41,
        name: "g".repeat(150),
        articles: vec![1, 1],
        gifts: 1,
        now: 250,
    };
    let given = hotel.store.give_club_gift(&choice).unwrap().unwrap();
    assert_eq!(given.len(), 2);
    assert_eq!(given[0].place.room, 0);
    assert_eq!(hotel.store.give_club_gift(&choice).unwrap(), None);
    assert_eq!(column(&hotel, "user_id", "id", "items"), "1,1");
    assert_eq!(
        column(&hotel, "LENGTH(catalog_name)", "id", "club_gift_claims"),
        "100"
    );
    assert_eq!(
        column(&hotel, "hc_gifts_claimed", "user_id", "users_settings"),
        "1,0"
    );
}

#[test]
fn a_gift_that_cannot_be_made_is_not_used_up() {
    let Some(hotel) = hotel() else { return };
    // Of this they can have one, and they have it.
    hotel.run(
        "UPDATE items_base SET item_name = 'wf_xtra_var_web_api' WHERE id = 1;
        INSERT INTO items (user_id, item_id, extra_data) VALUES (1, 1, '')",
    );
    let choice = Choice {
        user: 1,
        offer: 41,
        name: "box".to_owned(),
        articles: vec![1],
        gifts: 1,
        now: 250,
    };
    assert_eq!(hotel.store.give_club_gift(&choice).unwrap(), None);
    let counted = column(&hotel, "hc_gifts_claimed", "user_id", "users_settings");
    assert_eq!(counted, "0,0");
}

#[test]
fn what_counts_for_payday_begins_with_the_club() {
    let Some(hotel) = hotel() else { return };
    hotel.store.join_club(&joining(1, 1_000_000)).unwrap();
    assert_eq!(
        column(&hotel, "last_hc_payday", "user_id", "users_settings"),
        "900,0"
    );
}
