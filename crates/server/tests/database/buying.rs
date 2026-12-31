//! What is bought, in the database.

use octane_game::furniture::{Crest, CrestLook, Gift, Limited};
use octane_server::purse::{Booking, Currency};
use octane_server::shop::{
    Bargain, Dealings, Effect, ForumWay, Good, GuildMark, Order, Outcome, Parcel, Receipt, Refusal,
    Way,
};
use octane_server::store::Store;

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
        guild: None,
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
        unlocks: Vec::new(),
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
            guild: None,
        },
        Good::Furniture {
            article: 1,
            state: "shown".to_owned(),
            badge: Some(("HASNOT".to_owned(), "mocked".to_owned())),
            is_pair: false,
            is_hopper: true,
            guild: None,
        },
        Good::Furniture {
            article: 1,
            state: "shown".to_owned(),
            badge: Some(("has".to_owned(), "mocked".to_owned())),
            is_pair: false,
            is_hopper: false,
            guild: None,
        },
    ] {
        goods.push(good);
    }
    let receipt = done(buy(&hotel, &order(Way::Furniture, goods)));
    let states: Vec<&str> = receipt.furniture.iter().map(|i| i.state.as_str()).collect();
    assert_eq!(states, ["red", "blue", "door", "door", "mocked", "shown"]);
    assert_eq!(receipt.furniture[0].owner_name, "one");
    assert_eq!(receipt.is_mocked_for.as_deref(), Some("HASNOT"));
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
    assert_eq!(buy(&hotel, &limited(1)), Outcome::Refused(Refusal::Taken));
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
fn whoever_has_all_of_it_already_does_not_pay_again() {
    let Some(hotel) = hotel() else { return };
    let effect = Good::Effect(Effect {
        number: 7,
        lasts: 60,
    });
    let badge = |code: &str| Good::Badge(code.to_owned());
    for (goods, refusal) in [
        (vec![effect], Refusal::HasEffect),
        (vec![badge("HAS"), badge("has")], Refusal::HasBadge),
        (Vec::new(), Refusal::Impossible),
    ] {
        let outcome = buy(&hotel, &order(Way::Honours, goods));
        assert_eq!(outcome, Outcome::Refused(refusal));
    }
    assert_eq!(
        hotel.ask("SELECT CONCAT(credits, '') FROM users WHERE id = 1"),
        "100"
    );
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
fn nobody_buys_a_second_box_that_lets_programs_at_a_room() {
    let Some(hotel) = hotel() else { return };
    hotel.run(
        "INSERT INTO items_base (id, item_name, public_name, interaction_type) VALUES
             (1911, 'wf_xtra_var_web_api', '', 'default')",
    );
    let boxes = |count| {
        let one = Good::Furniture {
            article: 1911,
            state: String::new(),
            badge: None,
            is_pair: false,
            is_hopper: false,
            guild: None,
        };
        order(Way::Mixed, vec![one; count])
    };
    let refused = |outcome| {
        let Outcome::Refused(Refusal::EnoughBoxes(enough)) = outcome else {
            panic!("{outcome:?}");
        };
        assert_eq!(enough.text(), "wiredfurni.web_api.error.one_per_user");
    };
    refused(buy(&hotel, &boxes(2)));
    assert_eq!(done(buy(&hotel, &boxes(1))).furniture.len(), 1);
    refused(buy(&hotel, &boxes(1)));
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

fn parcel() -> Parcel {
    Parcel {
        to: 2,
        wrapping: 1,
        costs: 2,
        card: Gift {
            message: "for you".to_owned(),
            ..Gift::default()
        },
    }
}

#[test]
fn what_is_in_a_gift_is_nobodys_until_it_is_opened() {
    let Some(hotel) = hotel() else { return };
    let fauna = hotel.store.fauna().unwrap();
    let doors = Good::Furniture {
        article: 1,
        state: "door".to_owned(),
        badge: None,
        is_pair: true,
        is_hopper: false,
        guild: None,
    };
    let order = Order {
        edition: Some(Limited { number: 2, of: 2 }),
        ..order(Way::Mixed, vec![doors])
    };
    let given = done(hotel.store.give(&order, &parcel(), &fauna).unwrap());
    let [gift] = given.furniture.as_slice() else {
        panic!("one box: {given:?}");
    };
    assert_eq!((gift.owner, gift.limited), (2, None));
    let contents = Gift::read(&gift.state).contents.unwrap();
    assert_eq!(contents.len(), 2);
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(user_id, extra_data, limited_data ORDER BY id SEPARATOR ' ') FROM items WHERE extra_data = 'door'"),
        "0door2:2 0door2:2"
    );
    assert_eq!(
        hotel.ask(
            "SELECT CONCAT_WS(' ', user_id, item_id) FROM catalog_items_limited WHERE number = 2"
        ),
        format!("1 {}", contents[0]),
        "it is sold to who pays"
    );
    assert_eq!(
        hotel.ask("SELECT CONCAT(credits, '') FROM users WHERE id = 1"),
        "70"
    );
    assert_eq!(
        hotel.ask("SELECT CONCAT(COUNT(*), '') FROM logs_shop_purchases"),
        "0"
    );

    // One of them has got away since.
    hotel.run(&format!(
        "UPDATE items SET user_id = 1 WHERE id = {}",
        contents[1]
    ));
    let money = Booking::grant(2, Currency::CREDITS, 9, "economy.gift.credits");
    let open = |owner| {
        hotel
            .store
            .unwrap_gift(gift.id, owner, &contents, Some(&money))
    };
    assert_eq!(open(1).unwrap(), None, "it is not theirs");
    let unwrapped = open(2).unwrap().unwrap();
    assert_eq!(unwrapped.furniture.len(), 1);
    assert_eq!(unwrapped.furniture[0].owner_name, "two");
    assert_eq!(unwrapped.money.map(|line| line.after), Some(10));
    assert_eq!(open(2).unwrap(), None, "it is opened once");
}

#[test]
fn a_gift_nobody_can_pay_for_is_not_made() {
    let Some(hotel) = hotel() else { return };
    let fauna = hotel.store.fauna().unwrap();
    let poor = Order {
        user: 2,
        ..order(Way::Mixed, vec![furniture("")])
    };
    let given = hotel.store.give(&poor, &parcel(), &fauna).unwrap();
    assert_eq!(given, Outcome::Refused(Refusal::TooPoor));
    let empty = order(Way::Mixed, vec![]);
    let given = hotel.store.give(&empty, &parcel(), &fauna).unwrap();
    assert_eq!(given, Outcome::Refused(Refusal::Impossible));
    assert_eq!(hotel.ask("SELECT CONCAT(COUNT(*), '') FROM items"), "0");
}

#[test]
fn whom_a_gift_is_for_is_looked_up() {
    let Some(hotel) = hotel() else { return };
    let badges = ["has".to_owned(), "other".to_owned()];
    let them = |name| hotel.store.addressee(name, 2, &badges).unwrap();
    assert_eq!(them("nobody"), None);
    let one = them("one").unwrap();
    assert_eq!((one.id, one.blocks_sender, one.has_badge), (1, false, true));
    hotel.run("INSERT INTO users_blocked (user_id, target_id) VALUES (1, 2)");
    assert!(them("one").unwrap().blocks_sender);
    assert!(
        !hotel
            .store
            .addressee("two", 1, &badges)
            .unwrap()
            .unwrap()
            .has_badge
    );
}

const DEALS: &str = "\
INSERT INTO catalog_target_offers (id, offer_code, title, description, image, icon, end_timestamp, \
    credits, points, points_type, purchase_limit, catalog_item, vars) VALUES
    (1, 'one', 'Title', 'Text', 'big', 'small', 2000000000, 5, 1, 5, 3, 9, 'a;b'),
    (2, 'over', '', '', '', '', 1000, 5, 1, 5, 3, 9, '');";

fn bargain(times: i32) -> Bargain {
    Bargain {
        deal: 1,
        times,
        most: 3,
        credits: 5,
        points: 1,
        currency: Currency::new(5),
    }
}

#[test]
fn a_deal_is_had_as_often_as_it_says_and_no_more() {
    let Some(hotel) = hotel() else { return };
    hotel.run(DEALS);
    let deals = hotel.store.assortment().unwrap().deals;
    let [deal] = deals.as_slice() else {
        panic!("the other is over: {deals:?}");
    };
    assert_eq!(
        (deal.id, deal.code.as_str(), deal.words.as_str()),
        (1, "one", "a;b")
    );
    assert_eq!((deal.credits, deal.points, deal.currency), (5, 1, 5));
    assert_eq!((deal.most, deal.offer, deal.ends), (3, 9, 2_000_000_000));

    let fauna = hotel.store.fauna().unwrap();
    let free = Order {
        is_free: true,
        ..order(Way::Furniture, vec![furniture("")])
    };
    let strike = |times| hotel.store.strike(&free, &bargain(times), &fauna).unwrap();
    assert_eq!(
        strike(1).refusal,
        Some(Refusal::Impossible),
        "they have not seen it"
    );
    hotel.store.leave_deal(1, 1, 4).unwrap();
    assert_eq!(
        hotel.store.dealings(1, 1).unwrap(),
        Dealings { state: 0, had: 0 }
    );
    hotel.store.leave_deal(1, 1, 4).unwrap();
    assert_eq!(strike(4).refusal, Some(Refusal::Impossible));
    let struck = strike(2);
    assert_eq!((struck.receipts.len(), struck.refusal), (2, None));
    let paid: Vec<i32> = struck.paid.iter().map(|(.., line)| line.after).collect();
    assert_eq!(paid, [90, 8]);
    assert_eq!(strike(2).refusal, Some(Refusal::Impossible));
    assert_eq!(
        hotel.store.dealings(1, 1).unwrap(),
        Dealings { state: 4, had: 2 }
    );
    assert_eq!(hotel.ask("SELECT CONCAT(COUNT(*), '') FROM items"), "2");
}

#[test]
fn whatever_cannot_be_had_twice_is_paid_for_once() {
    let Some(hotel) = hotel() else { return };
    hotel.store.dealings(1, 1).unwrap();
    hotel.store.dealings(2, 1).unwrap();
    let fauna = hotel.store.fauna().unwrap();
    let badge = Order {
        is_free: true,
        ..order(Way::Honours, vec![Good::Badge("NEW".to_owned())])
    };
    let struck = hotel.store.strike(&badge, &bargain(3), &fauna).unwrap();
    assert_eq!(
        (struck.receipts.len(), struck.refusal),
        (1, Some(Refusal::HasBadge))
    );
    assert_eq!(
        hotel.ask("SELECT CONCAT(credits, '') FROM users WHERE id = 1"),
        "95"
    );
    assert_eq!(hotel.store.dealings(1, 1).unwrap().had, 1);

    let poor = Order { user: 2, ..badge };
    let struck = hotel.store.strike(&poor, &bargain(1), &fauna).unwrap();
    assert_eq!(
        (struck.receipts.len(), struck.refusal),
        (0, Some(Refusal::TooPoor))
    );
    assert_eq!(
        hotel.ask("SELECT CONCAT(COUNT(*), '') FROM users_badges WHERE user_id = 2"),
        "0"
    );
}

#[test]
fn furniture_of_a_group_shows_it_and_may_open_its_forum() {
    let Some(hotel) = hotel() else { return };
    hotel.run(
        "INSERT INTO rooms (id, owner_id, name) VALUES (5, 1, 'Theirs');
         INSERT INTO guilds_elements (id, firstvalue, secondvalue, type) VALUES
             (4, 'ffffff', '', 'base_color'), (4, 'c0ffee', '', 'symbol_color'),
             (4, 'b0bb1e', '', 'background_color');
         INSERT INTO guilds (id, user_id, name, room_id, color_one, color_two, badge, date_created) VALUES
             (3, 1, 'Ours', 5, 4, 4, 'b001', 1), (4, 2, 'Others', 5, 4, 9, 'b002', 1);",
    );
    let of = |guild, forum| {
        let mut good = furniture("");
        let Good::Furniture { guild: mark, .. } = &mut good else {
            unreachable!()
        };
        *mark = Some(GuildMark { guild, forum });
        Order {
            is_spared: (true, true),
            ..order(Way::Furniture, vec![good])
        }
    };
    let forums = || hotel.ask("SELECT GROUP_CONCAT(forum ORDER BY id) FROM guilds");

    let bought = done(buy(&hotel, &of(3, ForumWay::None)));
    let look = |badge: &str, second: &str| {
        Some(CrestLook {
            badge: badge.to_owned(),
            colours: ("c0ffee".to_owned(), second.to_owned()),
        })
    };
    let crest = bought.furniture[0].crest.as_deref();
    let right = Crest {
        guild: 3,
        look: look("b001", "b0bb1e"),
    };
    assert_eq!(crest, Some(&right));
    assert_eq!(forums(), "0,0");

    // Only its owner opens a forum with it, or staff, and anybody once there is one.
    let refused = Outcome::Refused(Refusal::Impossible);
    assert_eq!(buy(&hotel, &of(4, ForumWay::ForOwner)), refused);
    assert_eq!(buy(&hotel, &of(9, ForumWay::None)), refused);
    let bought = done(buy(&hotel, &of(3, ForumWay::ForOwner)));
    assert_eq!(bought.forums, [(3, "Ours".to_owned())]);
    assert_eq!(forums(), "1,0");
    let bought = done(buy(&hotel, &of(3, ForumWay::ForOwner)));
    assert_eq!(bought.forums, [], "it has one already");
    let bought = done(buy(&hotel, &of(4, ForumWay::ForAnybody)));
    let crest = bought.furniture[0].crest.as_deref();
    assert_eq!(
        crest.unwrap().look,
        look("b002", ""),
        "there is no such colour"
    );
    assert_eq!(forums(), "1,1");

    // A group without a room is none.
    hotel.run("UPDATE guilds SET room_id = 77 WHERE id = 3");
    let theirs = hotel.store.furniture_of(1).unwrap();
    let crests = theirs.iter().filter_map(|item| item.crest.as_deref());
    let without: Vec<_> = crests.filter(|crest| crest.look.is_none()).collect();
    assert_eq!(without.len(), 3);
}

#[test]
fn clothing_goes_into_a_wardrobe_once() {
    let Some(hotel) = hotel() else { return };
    let mut wanted = order(Way::Furniture, vec![furniture("a"), furniture("b")]);
    wanted.unlocks = vec![(1, 7)];
    let receipt = done(buy(&hotel, &wanted));
    assert_eq!(
        (receipt.furniture.len(), &receipt.unlocked[..]),
        (1, &[7][..])
    );
    let has = "SELECT GROUP_CONCAT(user_id, ':', clothing_id) FROM users_clothing";
    assert_eq!(hotel.ask(has), "1:7");
    let left = "SELECT GROUP_CONCAT(extra_data) FROM items WHERE user_id = 1";
    assert_eq!(hotel.ask(left), "b");
    let receipt = done(buy(&hotel, &wanted));
    assert_eq!((receipt.furniture.len(), receipt.unlocked), (2, vec![]));
    assert_eq!(hotel.ask(has), "1:7");
}
