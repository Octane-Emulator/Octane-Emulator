//! What is rented, in the database: kept for longer, kept for good, and gone.

use polaris_game::ItemId;
use polaris_server::furniture::rental::Extension;
use polaris_server::purse::{Booking, Currency};
use polaris_server::store::Store;

use crate::fixture::Fixture;

const RENTED: &str = "\
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) VALUES
    (1, 'one', '', 0, '', '', 100);
INSERT INTO users_currency (user_id, type, amount) VALUES (1, 5, 10);
INSERT INTO items_base (id, sprite_id, item_name, public_name, type) VALUES (1, 1, 'lamp', 'Lamp', 's');
INSERT INTO items (id, user_id, item_id, extra_data, limited_data, expires) VALUES
    (5, 1, 1, '', '0:0', 5000), (6, 1, 1, '', '0:0', -1);";

fn extension(item: i32, credits: i32, days: Option<i32>) -> Extension {
    Extension {
        item: ItemId::new(item),
        user: 1,
        bookings: Booking::for_rent(1, credits, (Currency::new(5), 4)),
        days,
        now: 1000,
    }
}

#[test]
fn a_rent_is_paid_and_put_off_together_or_not_at_all() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(RENTED);
    let extend = |extension: &Extension| hotel.store.extend_rent(extension).unwrap();
    let state = || {
        hotel.ask(
            "SELECT CONCAT_WS(' ', (SELECT GROUP_CONCAT(expires ORDER BY id) FROM items), \
                 (SELECT credits FROM users WHERE id = 1), \
                 (SELECT amount FROM users_currency WHERE user_id = 1 AND type = 5), \
                 (SELECT COUNT(*) FROM logs_economy))",
        )
    };
    let before = state();
    assert_eq!(before, "5000,-1 100 10 0");

    // They have not so much, it is their own already, it is somebody else's, or it is too late.
    assert_eq!(extend(&extension(5, 101, Some(1))), None);
    assert_eq!(extend(&extension(6, 1, Some(1))), None);
    let of_another = Extension {
        user: 2,
        ..extension(5, 1, Some(1))
    };
    assert_eq!(extend(&of_another), None);
    let too_late = Extension {
        now: 5000,
        ..extension(5, 1, Some(1))
    };
    assert_eq!(extend(&too_late), None);
    assert_eq!(state(), before);

    let extended = extend(&extension(5, 30, Some(2))).unwrap();
    assert_eq!(extended.until, Some(177_800));
    assert_eq!(extended.lines.len(), 2);
    assert_eq!((extended.lines[0].after, extended.lines[1].after), (70, 6));
    assert_eq!(state(), "177800,-1 70 6 2");
    assert_eq!(extend(&extension(5, 30, None)).unwrap().until, None);
    assert_eq!(state(), "-1,-1 40 2 4");
}

#[test]
fn only_what_has_run_out_is_gone() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(RENTED);
    // Either of them could be a Link.
    hotel.run(
        "INSERT INTO wired_link_endpoints (item_id, room_id, owner_id) VALUES (5, 1, 7), (6, 1, 7)",
    );
    let gone = |item: i32, now: i64| {
        let item = ItemId::new(item);
        hotel.store.discard_run_out(item, now).unwrap();
        hotel.ask("SELECT GROUP_CONCAT(id ORDER BY id) FROM items")
    };
    // It has been rented for longer meanwhile, or is somebody's own.
    assert_eq!(gone(5, 4000), "5,6");
    assert_eq!(gone(6, 9000), "5,6");
    assert_eq!(gone(5, 5000), "6");
    let left = hotel.ask("SELECT GROUP_CONCAT(item_id) FROM wired_link_endpoints");
    assert_eq!(left, "6", "it is on no network either");
}
