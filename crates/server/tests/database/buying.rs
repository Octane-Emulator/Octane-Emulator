//! What is bought, in the database.

use polaris_game::furniture::Limited;
use polaris_server::purse::Currency;
use polaris_server::shop::{Effect, Good, Order, Outcome, Receipt, Refusal, Way};
use polaris_server::store::Store;

use crate::fixture::Fixture;

const PEOPLE: &str = "\
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits) VALUES
    (1, 'one', '', 0, '', '', 100), (2, 'two', '', 0, '', '', 1);
INSERT INTO users_currency (user_id, type, amount) VALUES (1, 5, 10);
INSERT INTO items_base (id, sprite_id, item_name, public_name, type) VALUES (1, 1, 'chair', 'Chair', 's');
INSERT INTO pet_actions (pet_type, pet_name) VALUES (3, 'dog');
INSERT INTO pet_breeds (race, color_one, color_two, has_color_one, has_color_two, club_only) VALUES
    (3, 1, 2, '1', '0', '1'), (3, 4, 4, '1', '1', '0');
INSERT INTO catalog_items_limited (catalog_item_id, number, user_id) VALUES (9, 1, 0), (9, 2, 0);
INSERT INTO users_badges (user_id, slot_id, badge_code) VALUES (1, 0, 'HAS');
INSERT INTO users_effects (user_id, effect, duration, total) VALUES (1, 7, 0, 1);";

fn furniture(state: &str) -> Good {
    Good::Furniture {
        article: 1,
        state: state.to_owned(),
        badge: None,
        is_pair: false,
        is_hopper: false,
    }
}

fn order(way: Way, goods: Vec<Good>) -> Order {
    Order {
        user: 1,
        offer: 9,
        name: "an offer".to_owned(),
        amount: 1,
        way,
        is_single: goods.len() == 1,
        goods,
        credits: 30,
        points: 4,
        currency: Currency::new(5),
        is_spared: (false, false),
        is_free: false,
        edition: None,
        daily: None,
        rented_until: None,
        bubble: 0,
        now: 1000,
    }
}

fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

fn buy(hotel: &Fixture, order: &Order) -> Outcome {
    let fauna = hotel.store.fauna().unwrap();
    hotel.store.buy(order, &fauna).unwrap()
}

fn done(outcome: Outcome) -> Receipt {
    match outcome {
        Outcome::Done(receipt) => *receipt,
        Outcome::Refused(refusal) => panic!("{refusal:?}"),
    }
}

#[test]
fn furniture_is_made_and_paid_for() {
    let Some(hotel) = hotel() else { return };
    let mut goods = vec![furniture("red"), furniture("blue")];
    for good in [
        Good::Furniture {
            article: 1,
            state: "door".to_owned(),
            badge: None,
            is_pair: true,
            is_hopper: false,
        },
        Good::Furniture {
            article: 1,
            state: "shown".to_owned(),
            badge: Some(("HASNOT".to_owned(), "mocked".to_owned())),
            is_pair: false,
            is_hopper: true,
        },
        Good::Furniture {
            article: 1,
            state: "shown".to_owned(),
            badge: Some(("has".to_owned(), "mocked".to_owned())),
            is_pair: false,
            is_hopper: false,
        },
    ] {
        goods.push(good);
    }
    let receipt = done(buy(&hotel, &order(Way::Furniture, goods)));
    let states: Vec<&str> = receipt.furniture.iter().map(|i| i.state.as_str()).collect();
    assert_eq!(states, ["red", "blue", "door", "door", "mocked", "shown"]);
    assert_eq!(receipt.furniture[0].owner_name, "one");
    let paid: Vec<i32> = receipt.paid.iter().map(|(.., line)| line.after).collect();
    assert_eq!(paid, [70, 6]);
    assert_eq!(
        hotel.ask("SELECT CONCAT(COUNT(*), '') FROM items_teleports"),
        "1"
    );
    assert_eq!(
        hotel.ask("SELECT CONCAT(COUNT(*), '') FROM items_hoppers"),
        "1"
    );
    assert_eq!(
        hotel.ask(
            "SELECT GROUP_CONCAT(operation, reason, amount, SUBSTRING_INDEX(operation_id, ':', 3), \
             SUBSTRING_INDEX(operation_id, ':', -1) ORDER BY id) FROM logs_economy"
        ),
        "catalog_purchasecatalog.purchase-30catalog:1:9credits,\
         catalog_purchasecatalog.purchase-4catalog:1:9points"
    );
    let ids: Vec<String> = receipt.furniture.iter().map(|i| i.id.to_string()).collect();
    assert_eq!(
        hotel.ask(
            "SELECT CONCAT_WS(' ', timestamp, user_id, catalog_item_id, item_ids, catalog_name, \
             cost_credits, cost_points, points_type, amount) FROM logs_shop_purchases"
        ),
        format!("1000 1 9 {} an offer 30 4 5 1", ids.join(";"))
    );
}

#[test]
fn whoever_cannot_pay_gets_nothing() {
    let Some(hotel) = hotel() else { return };
    let poor = Order {
        user: 2,
        ..order(Way::Furniture, vec![furniture("")])
    };
    assert_eq!(buy(&hotel, &poor), Outcome::Refused(Refusal::TooPoor));
    let nobody = Order { user: 99, ..poor };
    assert_eq!(buy(&hotel, &nobody), Outcome::Refused(Refusal::Impossible));
    assert_eq!(hotel.ask("SELECT CONCAT(COUNT(*), '') FROM items"), "0");
    let spared = Order {
        user: 2,
        is_spared: (true, true),
        ..nobody
    };
    assert_eq!(done(buy(&hotel, &spared)).paid, []);
}

#[test]
fn a_copy_of_an_edition_is_sold_once() {
    let Some(hotel) = hotel() else { return };
    let limited = |number| Order {
        edition: Some(Limited { number, of: 2 }),
        ..order(Way::Furniture, vec![furniture("")])
    };
    let first = done(buy(&hotel, &limited(1)));
    assert_eq!(
        first.furniture[0].limited,
        Some(Limited { number: 1, of: 2 })
    );
    assert_eq!(
        buy(&hotel, &limited(1)),
        Outcome::Refused(Refusal::Impossible)
    );
    let careful = |daily| Order {
        daily: Some(daily),
        ..limited(2)
    };
    for (daily, refusal) in [
        ((1, 5), Refusal::EnoughToday(1)),
        ((5, 1), Refusal::EnoughOfItToday(1)),
    ] {
        assert_eq!(buy(&hotel, &careful(daily)), Outcome::Refused(refusal));
    }
    done(buy(&hotel, &careful((5, 5))));
}

#[test]
fn badges_and_effects_are_somebodys() {
    let Some(hotel) = hotel() else { return };
    let has = order(Way::Honours, vec![Good::Badge("has".to_owned())]);
    assert_eq!(buy(&hotel, &has), Outcome::Refused(Refusal::HasBadge));
    let effect = |number| Good::Effect(Effect { number, lasts: 60 });
    let goods = vec![
        Good::Badge("has".to_owned()),
        Good::Badge("NEW".to_owned()),
        effect(7),
        effect(8),
        effect(8),
    ];
    let receipt = done(buy(&hotel, &order(Way::Honours, goods)));
    assert_eq!(receipt.badges.len(), 1);
    assert_eq!(receipt.badges[0].owners, 1);
    // What they had for good they still have for good.
    let lasts: Vec<i32> = receipt.effects.iter().map(|effect| effect.lasts).collect();
    assert_eq!(lasts, [0, 60, 60]);
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(effect, ':', total ORDER BY effect) FROM users_effects"),
        "7:2,8:2"
    );
    let mixed = order(Way::Mixed, vec![effect(7), furniture("")]);
    assert_eq!(buy(&hotel, &mixed), Outcome::Refused(Refusal::HasEffect));
}

#[test]
fn bots_and_pets_come_to_somebody() {
    let Some(hotel) = hotel() else { return };
    let bot = Good::Bot {
        name: "Bob".to_owned(),
        motto: "Hi".to_owned(),
        figure: "hd-1-1".to_owned(),
        gender: "F".to_owned(),
        kind: "bartender".to_owned(),
    };
    let pet = Good::Pet {
        name: "Rex".to_owned(),
        species: 3,
        breed: 4,
        colour: "FFFFFF".to_owned(),
    };
    let receipt = done(buy(&hotel, &order(Way::Companions, vec![bot, pet])));
    assert_eq!(receipt.bots, hotel.store.bots_of(1).unwrap());
    let fauna = hotel.store.fauna().unwrap();
    assert_eq!(receipt.pets, hotel.store.pets_of(1, &fauna).unwrap());
    assert_eq!(receipt.pets[0].breed, 4);

    assert!(fauna.sells(3, 2, true) && !fauna.sells(3, 2, false));
    assert!(fauna.sells(3, 4, false) && !fauna.sells(3, 9, true));
}

#[test]
fn a_bubble_comes_once() {
    let Some(hotel) = hotel() else { return };
    let bubble = Order {
        bubble: 77,
        rented_until: Some(5000),
        ..order(Way::Mixed, vec![])
    };
    assert!(done(buy(&hotel, &bubble)).has_new_bubble);
    assert_eq!(buy(&hotel, &bubble), Outcome::Refused(Refusal::HasBubble));
    let chair = Order {
        goods: vec![furniture("")],
        ..bubble
    };
    let receipt = done(buy(&hotel, &chair));
    assert!(!receipt.has_new_bubble);
    assert_eq!(receipt.furniture[0].rented_until, Some(5000));
    assert_eq!(
        hotel.ask("SELECT SUBSTRING_INDEX(operation_id, ':', 2) FROM logs_economy LIMIT 1"),
        "catalog-payment:1"
    );
}
