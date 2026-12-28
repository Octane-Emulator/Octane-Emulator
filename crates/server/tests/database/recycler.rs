//! Giving furniture for a box, and opening that.

use polaris_server::purse::{Booking, Currency};
use polaris_server::recycler::{Exchange, Opened, Prize};
use polaris_server::store::Store as _;

use super::Fixture;

const THINGS: &str = r"
INSERT INTO items_base (id, item_name, public_name, customparams) VALUES
    (90, 'chair', '', ''), (91, 'ecotron_box', '', ''), (92, 'lamp', '', '');
INSERT INTO recycler_prizes (rarity, item_id, chat_style_id) VALUES (1, 92, 0), (5, 0, 40), (6, 12345, 0);
INSERT INTO items (id, user_id, item_id, extra_data) VALUES
    (700, 7, 90, ''), (701, 7, 90, ''), (702, 8, 90, ''), (703, 7, 90, '');
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits, auth_ticket) VALUES
    (7, 'seven', '', 0, '', '', 0, '');
INSERT INTO users_currency (user_id, type, amount) VALUES (7, 0, 25);
";

fn exchange(spent: Vec<i32>, prize: Prize) -> Exchange {
    Exchange {
        user: 7,
        spent,
        gives: 91,
        day: "1-2-2026".to_owned(),
        prize,
        booking: Some(Booking::grant(
            7,
            Currency::DUCKETS,
            -10,
            "recycler.exchange",
        )),
    }
}

fn left(hotel: &Fixture) -> String {
    hotel.ask(
        "SELECT CONCAT((SELECT COUNT(*) FROM items), ' ', (SELECT COUNT(*) FROM items_presents), ' ', \
         (SELECT amount FROM users_currency WHERE user_id = 7 AND type = 0), ' ', \
         (SELECT COUNT(*) FROM users_chat_styles))",
    )
}

#[test]
fn prizes_are_furniture_or_bubbles() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(THINGS);
    let mut prizes = hotel.store.recycler_prizes().unwrap();
    prizes.sort_by_key(|(level, _)| *level);
    let right = [
        (1, Prize::Furniture(92)),
        (5, Prize::Bubble(40)),
        (6, Prize::Furniture(12345)),
    ];
    assert_eq!(prizes, right);
}

#[test]
fn a_box_is_given_for_all_of_it_or_nothing_is_taken() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(THINGS);
    let give = |spent, prize| hotel.store.recycle(&exchange(spent, prize)).unwrap();
    // One is not theirs, and one is not there.
    for last in [702, 799] {
        assert_eq!(give(vec![700, last], Prize::Furniture(92)), None);
        assert_eq!(left(&hotel), "4 0 25 0");
    }
    let given = give(vec![700, 701], Prize::Furniture(92)).unwrap();
    assert_eq!(given.paid.unwrap().after, 15);
    let [parcel] = given.gives.as_slice() else {
        panic!("{:?}", given.gives)
    };
    assert_eq!((parcel.owner, parcel.article), (7, 91));
    assert_eq!(parcel.state, "1-2-2026");
    assert_eq!(left(&hotel), "3 1 15 0");

    // It is nobody else's to open, and is empty once it is open.
    let open = |user| hotel.store.open_box(parcel.id, user, 5).unwrap();
    assert_eq!(open(8), Opened::Shut);
    assert_eq!(left(&hotel), "3 1 15 0");
    let Opened::Furniture(items) = open(7) else {
        panic!("it is a lamp")
    };
    let owners: Vec<_> = items
        .iter()
        .map(|item| (item.owner, item.article))
        .collect();
    assert_eq!(owners, [(7, 92)]);
    assert_eq!(left(&hotel), "3 0 15 0");
    assert_eq!(open(7), Opened::Shut);

    let given = give(vec![703], Prize::Bubble(40)).unwrap();
    // There is not enough left for another.
    assert_eq!(give(vec![items[0].id], Prize::Furniture(92)), None);
    assert_eq!(left(&hotel), "3 1 5 0");
    let opened = hotel.store.open_box(given.gives[0].id, 7, 5).unwrap();
    assert_eq!(opened, Opened::Bubble(40, true));
    assert_eq!(left(&hotel), "2 0 5 1");
}

#[test]
fn a_box_with_nothing_the_hotel_has_stays_shut() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(THINGS);
    hotel.run(
        "INSERT INTO items_presents (item_id, base_item_reward) VALUES (700, 12345), (703, -40);
INSERT INTO users_chat_styles (user_id, style_id) VALUES (7, 40);",
    );
    let open = |gift| hotel.store.open_box(gift, 7, 5).unwrap();
    assert_eq!(open(700), Opened::Shut);
    assert_eq!(left(&hotel), "4 2 25 1");
    assert_eq!(open(701), Opened::Empty);
    assert_eq!(open(703), Opened::Bubble(40, false), "they had it");
    assert_eq!(left(&hotel), "2 1 25 1");
}
