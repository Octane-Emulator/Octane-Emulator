//! What people may do in a day, in the database.

use polaris_server::purse::{Booking, Currency};
use polaris_server::respect::records::RespectRecords as _;
use polaris_server::respect::{Allowance, Refilled};

use crate::fixture::Fixture;

const NOW: i64 = 1_700_000_000;
const A_DAY: i64 = 86_400;

const HOTEL: &str = "\
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) VALUES
    (1, 'one', '', 0, '', '', 100), (2, 'two', '', 0, '', '', 100);
INSERT INTO users_settings (user_id, daily_respect_points, daily_pet_respect_points,
        daily_respect_replenishes, tags) VALUES
    (1, 0, 0, 1, 'a;;b;'), (2, 1, 1, 0, '');
INSERT INTO users_currency (user_id, type, amount) VALUES (1, 0, 60), (2, 0, 60);";

const LOOK: &str = "SELECT GROUP_CONCAT(CONCAT_WS('|', daily_respect_points, \
     daily_pet_respect_points, daily_respect_replenishes) ORDER BY user_id) FROM users_settings";

fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(HOTEL);
    Some(hotel)
}

#[test]
fn everybody_has_their_respects_again_once_a_day() {
    let Some(hotel) = hotel() else { return };
    let daily = Allowance {
        for_people: 3,
        for_pets: 4,
        replenishes: 2,
    };
    let refill = |now| hotel.store.refill(daily, A_DAY, now).unwrap();
    let first = Refilled {
        at: NOW,
        is_new: true,
    };
    assert_eq!(refill(NOW), first);
    assert_eq!(hotel.ask(LOOK), "3|4|2,3|4|2");

    hotel.run("UPDATE users_settings SET daily_respect_points = 0;");
    let still = Refilled {
        is_new: false,
        ..first
    };
    assert_eq!(refill(NOW + A_DAY), still);
    assert_eq!(hotel.ask(LOOK), "0|4|2,0|4|2");
    assert!(refill(NOW + A_DAY + 1).is_new);
    assert_eq!(hotel.ask(LOOK), "3|4|2,3|4|2");
}

#[test]
fn respects_are_bought_back_or_nothing_is_paid() {
    let Some(hotel) = hotel() else { return };
    let price = |user, amount| Booking::grant(user, Currency::DUCKETS, amount, "economy.test");
    let replenish = |user, amount| {
        let price = price(user, amount);
        hotel.store.replenish(user, 3, Some(&price)).unwrap()
    };
    assert_eq!(replenish(1, -61), None);
    assert_eq!(hotel.ask(LOOK), "0|0|1,1|1|0");
    assert_eq!(replenish(1, -50).unwrap().unwrap().after, 10);
    assert_eq!(hotel.ask(LOOK), "3|0|0,1|1|0");
    // Neither of them can do it again, and neither pays.
    assert_eq!((replenish(1, -5), replenish(2, -5)), (None, None));
    assert_eq!(hotel.store.replenish(2, 3, None).unwrap(), None);
    let money = "SELECT GROUP_CONCAT(amount ORDER BY user_id) FROM users_currency WHERE type = 0";
    assert_eq!(hotel.ask(money), "10,60");
}

#[test]
fn what_somebody_says_of_themselves_is_as_it_is_kept() {
    let Some(hotel) = hotel() else { return };
    let tags = |user| hotel.store.own_tags(user).unwrap();
    assert_eq!(tags(1).as_deref(), Some("a;;b;"));
    assert_eq!((tags(2).as_deref(), tags(3)), (Some(""), None));
}
