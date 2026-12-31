//! Furniture that changes hands.

use octane_server::purse::Verdict;
use octane_server::store::Store;
use octane_server::trade::{Deal, Party};

use crate::fixture::Fixture;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits, auth_ticket)
    VALUES (1, 'Ada', '', 0, '', '', 100, ''), (2, 'Zoe', '', 0, '', '', 5, '');
INSERT INTO users_settings (user_id) VALUES (1);
INSERT INTO items (id, user_id, room_id, item_id, wall_pos, extra_data, wired_data)
    VALUES (11, 1, 0, 3, '', '', ''), (12, 1, 0, 4, '', '', ''), (21, 2, 0, 3, '', '', '');
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

/// Ada gives 11, and 12 that is worth 50 credits, and Zoe gives this.
fn deal(zoe_gives: i32) -> Deal {
    let party = |user, gives: &[(i32, i32)], credits| Party {
        user,
        address: "10.0.0.7".parse().unwrap(),
        gives: gives.to_vec(),
        credits,
    };
    Deal {
        parties: [
            party(1, &[(11, 0), (12, 50)], 0),
            party(2, &[(zoe_gives, 0)], 50),
        ],
        logged_at: Some(900),
    }
}

#[test]
fn a_deal_is_done_and_written_down() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let Verdict::Done(lines) = hotel.store.trade(&deal(21)).unwrap() else {
        panic!("it is all theirs");
    };
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].after, 55);
    let owners = "SELECT GROUP_CONCAT(id, '=', user_id ORDER BY id) FROM items";
    assert_eq!(hotel.ask(owners), "11=2,21=1");
    assert_eq!(
        hotel.ask(
            "SELECT CONCAT_WS(' ', user_one_id, user_two_id, user_one_ip, timestamp, \
             user_one_item_count, user_two_item_count) FROM room_trade_log"
        ),
        "1 2 10.0.0.7 900 2 1"
    );
    assert_eq!(
        hotel.ask(
            "SELECT GROUP_CONCAT(item_id, '=', user_id ORDER BY item_id) FROM room_trade_log_items"
        ),
        "11=1,12=1,21=2"
    );
    assert_eq!(
        hotel.ask(
            "SELECT CONCAT_WS(' ', user_id, actor_id, operation, reason, amount, \
             context = CONCAT('tradeId=', (SELECT id FROM room_trade_log)), \
             operation_id LIKE 'room-trade:%:recipient:2') FROM logs_economy"
        ),
        "2 1 trade_credit_conversion room.trade.credit_furni 50 1 1"
    );
}

#[test]
fn a_deal_about_what_is_not_theirs_is_not_done() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    assert_eq!(hotel.store.trade(&deal(99)).unwrap(), Verdict::Refused(0));
    hotel.run("UPDATE users SET credits = 2147483647 WHERE id = 2;");
    assert_eq!(hotel.store.trade(&deal(21)).unwrap(), Verdict::Refused(0));
    let owners = "SELECT GROUP_CONCAT(id, '=', user_id ORDER BY id) FROM items";
    assert_eq!(hotel.ask(owners), "11=1,12=1,21=2");
    assert_eq!(
        hotel.ask("SELECT CONCAT(COUNT(*)) FROM room_trade_log"),
        "0"
    );
}

/// As many as somebody can offer, of which the database is asked about some at a time.
#[test]
fn a_great_deal_changes_hands_or_none_of_it() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "INSERT INTO items (id, user_id, room_id, item_id, wall_pos, extra_data, wired_data) \
             SELECT 1000 + seq, 1, 0, 3, '', '', '' FROM seq_1_to_1500; \
         UPDATE items SET user_id = 9 WHERE id = 2500;",
    );
    let mut deal = deal(21);
    deal.parties[0].gives = (1001..=2500).map(|item| (item, 0)).collect();
    deal.parties[1].credits = 0;
    let count = |what: &str| hotel.ask(&format!("SELECT CONCAT(COUNT(*)) FROM {what}"));
    // The very last is somebody else's.
    assert_eq!(hotel.store.trade(&deal).unwrap(), Verdict::Refused(0));
    assert_eq!(count("items WHERE user_id = 2"), "1");
    assert_eq!(count("room_trade_log_items"), "0");
    hotel.run("UPDATE items SET user_id = 1 WHERE id = 2500;");
    assert!(matches!(
        hotel.store.trade(&deal).unwrap(),
        Verdict::Done(_)
    ));
    assert_eq!(count("items WHERE user_id = 2 AND id > 1000"), "1500");
    assert_eq!(count("room_trade_log_items"), "1501");
}

#[test]
fn a_trade_that_is_not_to_be_written_down_is_not() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let mut deal = deal(21);
    deal.logged_at = None;
    assert!(matches!(
        hotel.store.trade(&deal).unwrap(),
        Verdict::Done(_)
    ));
    assert_eq!(
        hotel.ask("SELECT CONCAT(COUNT(*)) FROM room_trade_log"),
        "0"
    );
}

#[test]
fn whoever_is_kept_from_trading_is_counted() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let now = "SELECT CONCAT(can_trade, ' ', tradelock_amount) FROM users_settings";
    hotel.store.allow_trading(1, false).unwrap();
    assert_eq!(hotel.ask(now), "0 1");
    hotel.store.allow_trading(1, true).unwrap();
    assert_eq!(hotel.ask(now), "1 1");
}
