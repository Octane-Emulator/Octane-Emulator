//! The books, and what people have.

use polaris_server::purse::{Booking, Currency, Verdict, Worth};
use polaris_server::store::{Caller, Login, Store};
use polaris_session::ticket;

use crate::fixture::Fixture;

const PEOPLE: &str = "
INSERT INTO permission_ranks (id, rank_name, auto_credits_amount, auto_pixels_amount, auto_gotw_amount, auto_points_amount)
    VALUES (1, 'User', 3, NULL, 4, 5);
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits, `rank`, auth_ticket)
    VALUES (1, 'Ada', '', 0, '', '', 100, 1, 'a-ticket'), (2, 'Zoe', '', 0, '', '', 5, 1, '');
INSERT INTO users_currency (user_id, type, amount) VALUES (1, 0, 50), (1, 5, -7);
INSERT INTO items (id, user_id, room_id, item_id, wall_pos, extra_data, wired_data)
    VALUES (11, 1, 0, 3, '', '', ''), (12, 1, 0, 3, '', '', '');
INSERT INTO builders_club_items (item_id, user_id, room_id) VALUES (12, 1, 0);
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

fn credits(user: i32, amount: i32) -> Booking {
    Booking::grant(user, Currency::CREDITS, amount, "economy.api.credits")
}

#[test]
fn somebody_comes_in_with_what_they_have() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let ticket = ticket::validate("a-ticket").unwrap();
    let caller = Caller {
        address: "127.0.0.1".parse().unwrap(),
        machine: String::new(),
    };
    let Login::Known(account) = hotel.store.redeem(&ticket, &caller, 0).unwrap() else {
        panic!("they are not let in");
    };
    let has = |currency| account.purse.amount(Currency::new(currency));
    assert_eq!([-1, 0, 5, 9].map(has), [100, 50, 0, 0]);
    let allowance = account.rank.allowance;
    assert_eq!(
        [
            allowance.credits,
            allowance.duckets,
            allowance.week,
            allowance.points
        ],
        [3, 0, 4, 5]
    );
}

#[test]
fn every_change_is_in_the_books() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let first = store.book(&[credits(1, 20)]).unwrap().first().unwrap();
    assert_eq!(first.after, 120);
    let diamonds = Booking::by_command(2, Currency::new(5), 8, "cmd_points", 1);
    let second = store.book(&[diamonds]).unwrap().first().unwrap();
    assert_eq!(second.after, 8);
    assert!(second.line > first.line);

    assert_eq!(
        hotel.ask("SELECT CONCAT(credits) FROM users WHERE id = 1"),
        "120"
    );
    assert_eq!(
        hotel.ask("SELECT CONCAT(amount) FROM users_currency WHERE user_id = 2 AND type = 5"),
        "8"
    );
    let line = |id: u64| {
        hotel.ask(&format!(
            "SELECT CONCAT_WS(' ', user_id, actor_id, operation, reason, currency_type, amount, \
             balance_before, balance_after, item_id IS NULL) FROM logs_economy WHERE id = {id}"
        ))
    };
    assert_eq!(
        line(first.line),
        "1 1 credit_grant economy.api.credits -1 20 100 120 1"
    );
    assert_eq!(
        line(second.line),
        "2 1 currency_grant command.cmd_points 5 8 0 8 1"
    );
    let name = hotel.ask(&format!(
        "SELECT operation_id FROM logs_economy WHERE id = {}",
        second.line
    ));
    assert!(name.starts_with("cmd_points:1:"), "{name}");
}

#[test]
fn what_cannot_all_be_done_is_not_done_at_all() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let pay = |from, to, amount| {
        store
            .book(&Booking::payment(from, to, Currency::CREDITS, amount))
            .unwrap()
    };
    assert_eq!(pay(2, 1, 6), Verdict::Refused(0));
    hotel.run("UPDATE users SET credits = 2147483647 WHERE id = 1;");
    assert_eq!(pay(2, 1, 1), Verdict::Refused(1));
    assert_eq!(pay(2, 9, 1), Verdict::Refused(1), "there is no such user");
    let left = "SELECT CONCAT(credits) FROM users WHERE id = 2";
    assert_eq!(hotel.ask(left), "5");
    assert_eq!(hotel.ask("SELECT CONCAT(COUNT(*)) FROM logs_economy"), "0");

    let Verdict::Done(sides) = pay(1, 2, 7) else {
        panic!("they have it");
    };
    assert_eq!(sides.len(), 2);
    assert_eq!(sides[1].after, 12);
    assert_eq!(
        hotel.ask(
            "SELECT CONCAT(COUNT(DISTINCT SUBSTRING_INDEX(operation_id, ':', 3))) FROM logs_economy"
        ),
        "1",
        "both sides are of one payment"
    );
}

#[test]
fn furniture_is_exchanged_once_by_whoever_has_it() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let worth = Worth {
        currency: Currency::CREDITS,
        amount: 50,
    };
    let exchange = |user, item| {
        let booking = Booking::for_furniture(user, item, worth, "CF_50_bar");
        store.exchange(item, &booking).unwrap()
    };
    assert_eq!(exchange(2, 11), Verdict::Refused(0));
    assert_eq!(exchange(1, 12), Verdict::Refused(0), "it is on loan");
    assert_eq!(exchange(1, 11).first().unwrap().after, 150);
    assert_eq!(exchange(1, 11), Verdict::Refused(0));
    assert_eq!(hotel.ask("SELECT CONCAT(COUNT(*)) FROM items"), "1");
    assert_eq!(
        hotel.ask("SELECT CONCAT_WS(' ', operation_id, item_id, context) FROM logs_economy"),
        "furniture-redeem:11 11 CF_50_bar"
    );
}

#[test]
fn two_who_pay_each_other_at_once_do_not_wait_for_ever() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    std::thread::scope(|scope| {
        for (from, to) in [(1, 2), (2, 1)] {
            scope.spawn(move || {
                for _ in 0..20 {
                    let sides = Booking::payment(from, to, Currency::CREDITS, 1);
                    store.book(&sides).unwrap();
                }
            });
        }
    });
    assert_eq!(hotel.ask("SELECT CONCAT(SUM(credits)) FROM users"), "105");
}

#[test]
fn somebody_is_found_by_their_name() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    assert_eq!(hotel.store.user_called("Ada").unwrap(), Some((1, 1)));
    assert_eq!(hotel.store.user_called("Bo").unwrap(), None);
}
