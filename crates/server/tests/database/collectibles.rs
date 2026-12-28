//! Collectibles: how somebody comes by them, and what is written down of that.

use polaris_game::room::profile::Gender;
use polaris_server::collectible::{Gains, Way};
use polaris_server::purse::{Booking, Currency};
use polaris_server::store::Store as _;

use super::Fixture;

const THINGS: &str = r"
INSERT INTO items_base (id, sprite_id, item_name, public_name, customparams) VALUES
    (90, 900, 'chair', '', ''), (91, 901, 'coat', '', '33, 34'), (92, 902, 'box', '', '');
INSERT INTO collectible_products (product_code, product_type, item_type_id, score, collection_id, emerald_price,
    shop_enabled, mint_limit, sort_order) VALUES
    ('chair', 1, '90', 10, 'one', 30, 1, 2, 1), ('coat', 11, ' 91', 5, 'one', 0, 0, -1, 0),
    ('badge', 4, 'NFT1', 1, NULL, 0, 0, -1, 2), ('glow', 2, '13', 1, NULL, 0, 0, -1, 3),
    ('gone', 1, '90', 1, NULL, 0, 0, 0, 4), ('ghost', 1, '12345', 1, NULL, 0, 0, 1, 5);
INSERT INTO collectible_collections (collection_id, name, completion_xp, reward_product_code, bonus_product_code,
    bonus_start, bonus_end, enabled, sort_order) VALUES
    ('one', 'One', 100, 'badge', 'gone', 0, 99, 1, 0), ('off', 'Off', 100, NULL, NULL, 0, 0, 0, 0);
INSERT INTO collectible_level_rewards (id, min_level, product_code, claim_limit) VALUES (3, 2, 'glow', 2);
INSERT INTO collectible_reward_boxes (item_id, product_code, weight) VALUES (92, 'badge', 0), (92, 'gone', 900), (92, 'ghost', 1);
INSERT INTO collectible_mintables (item_id, product_code, price, start_time, end_time) VALUES (90, 'chair', 2, 0, 50);
INSERT INTO collectible_mint_token_offers (offer_id, product_code, silver_price, amount) VALUES (4, 's', 6, 3), (5, 't', -1, -1);
INSERT INTO collectible_avatar_outfits (product_code, figure, gender, contract_key) VALUES ('coat', 'hd-1-2', 'f', ' ');
INSERT INTO items (id, user_id, room_id, item_id, extra_data) VALUES
    (700, 7, 0, 90, ''), (701, 7, 5, 92, ''), (702, 7, 5, 92, ''), (703, 8, 5, 92, '');
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, credits, auth_ticket, look, gender) VALUES
    (7, 'seven', '', 0, '', '', 0, '', 'hd-9-9', 'M'), (8, 'eight', '', 0, '', '', 0, 'eight', 'hd-9-9', 'M');
INSERT INTO users_currency (user_id, type, amount) VALUES (7, 1001, 45), (7, 1000, 25);
";

fn costs(currency: i32, amount: i32) -> Booking {
    Booking::grant(7, Currency::new(currency), -amount, "collectibles.shop")
}

fn serials(gains: Option<Gains>) -> Vec<(String, i32)> {
    let tokens = gains.into_iter().flat_map(|gains| gains.tokens);
    tokens.map(|token| (token.product, token.serial)).collect()
}

fn one(product: &str, serial: i32) -> Vec<(String, i32)> {
    vec![(product.to_owned(), serial)]
}

/// Tokens, claims, tokens spent on them, what is written down of money, emeralds and silver.
fn left(hotel: &Fixture) -> String {
    hotel.ask(
        "SELECT CONCAT((SELECT COUNT(*) FROM users_collectibles), ' ', \
         (SELECT COALESCE(SUM(claimed_amount), 0) FROM users_collectible_claims), ' ', \
         (SELECT COUNT(*) FROM collectible_claim_assets), ' ', \
         (SELECT COUNT(*) FROM logs_economy), ' ', \
         (SELECT amount FROM users_currency WHERE user_id = 7 AND type = 1001), ' ', \
         (SELECT amount FROM users_currency WHERE user_id = 7 AND type = 1000))",
    )
}

#[test]
fn there_are_only_so_many_and_each_is_paid_for() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(THINGS);
    let buy = |price| {
        let way = Way::Bought("CHAIR".to_owned(), costs(1001, price));
        hotel.store.collect(7, &way, true, 5).unwrap()
    };
    let bought = buy(30).unwrap();
    assert_eq!(bought.receipt.furniture.len(), 1);
    assert_eq!(bought.receipt.furniture[0].article, 90);
    assert_eq!(bought.receipt.paid[0].2.after, 15);
    // It is called what the hotel calls it, not what was asked for.
    assert_eq!(serials(Some(bought)), one("chair", 1));
    assert_eq!(left(&hotel), "1 0 0 1 15 25");
    assert_eq!(buy(30), None, "that is too much");
    assert_eq!(serials(buy(5)), one("chair", 2));
    assert_eq!(buy(5), None, "there were two");
    assert_eq!(left(&hotel), "2 0 0 2 10 25");
    let stored = "SELECT CONCAT(user_id, ' ', serial, ' ', source, ' ', created_at) FROM users_collectibles \
                  ORDER BY asset_id DESC LIMIT 1";
    assert_eq!(hotel.ask(stored), "7 2 shop 5");
    let given = |code: &str| {
        let way = Way::Given(code.to_owned());
        serials(hotel.store.collect(7, &way, false, 5).unwrap())
    };
    assert_eq!(given("no such"), []);
    assert_eq!(given("gone"), []);
    assert_eq!(given("ghost"), one("ghost", 1));
}

#[test]
fn a_whole_set_is_rewarded_once_for_the_same_tokens() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(THINGS);
    let collect = |user, way: Way| hotel.store.collect(user, &way, true, 60).unwrap();
    let give = |user, code: &str| collect(user, Way::Given(code.to_owned())).unwrap();
    let set = |user, is_bonus| collect(user, Way::Set("one".to_owned(), is_bonus));
    give(7, "chair");
    assert_eq!(set(7, false), None);
    let coat = give(7, "coat");
    assert_eq!(
        coat.receipt.furniture.len(),
        0,
        "it says ' 91', which is no number"
    );
    let collector = hotel.store.collector(7).unwrap();
    assert_eq!(collector.parts(), [33, 34]);
    assert_eq!((collector.score(), collector.stamps), (115, 0));
    let codes: Vec<_> = collector.products.iter().map(|one| &one.code[..]).collect();
    assert_eq!(codes, ["coat", "chair", "badge", "glow", "gone", "ghost"]);

    assert_eq!(set(7, true), None, "there is no more of it");
    assert_eq!(left(&hotel), "2 0 0 0 45 25");
    let reward = set(7, false).unwrap();
    assert_eq!(reward.receipt.badges[0].code, "NFT1");
    assert_eq!(serials(Some(reward)), one("badge", 1));
    assert_eq!(left(&hotel), "3 1 2 0 45 25");
    assert_eq!(set(7, false), None);

    // Whoever is given the same tokens does not get it for them.
    let handover = hotel
        .store
        .pass_collectibles_on((7, 8), Some(&costs(1000, 20)));
    let handover = handover.unwrap().unwrap();
    assert_eq!(
        (handover.tokens.len(), handover.paid.unwrap().after),
        (3, 5)
    );
    let spent = hotel.store.collector(8).unwrap().spent;
    assert_eq!(spent.len(), 2);
    assert_eq!(set(8, false), None);
    assert_eq!(
        hotel
            .store
            .pass_collectibles_on((8, 7), Some(&costs(1000, 20)))
            .unwrap(),
        None
    );
    give(8, "chair");
    assert_eq!(set(8, false), None);
    give(8, "coat");
    assert_eq!(serials(set(8, false)), one("badge", 2));
}

#[test]
fn a_level_is_rewarded_as_often_as_it_says() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(THINGS);
    let collect = |way: Way| hotel.store.collect(7, &way, true, 60).unwrap();
    collect(Way::Given("chair".to_owned()));
    assert_eq!(collect(Way::Levels(11)), None);
    let gains = collect(Way::Levels(10)).unwrap();
    assert_eq!(gains.tokens.len(), 2);
    assert_eq!(
        gains.receipt.effects.len(),
        1,
        "it is for good the first time"
    );
    assert_eq!(left(&hotel), "3 2 1 0 45 25");
    assert_eq!(collect(Way::Levels(10)), None);
    let lasts =
        "SELECT CONCAT(effect, ' ', duration, ' ', total) FROM users_effects WHERE user_id = 7";
    assert_eq!(hotel.ask(lasts), "13 0 1");

    assert_eq!(hotel.store.raise_score(7, 50).unwrap(), 50);
    assert_eq!(hotel.store.raise_score(7, 20).unwrap(), 50);
}

#[test]
fn a_box_or_a_relic_is_gone_only_for_something() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(THINGS);
    let there = || hotel.ask("SELECT GROUP_CONCAT(id ORDER BY id) FROM items");
    let collect = |way: Way, now| serials(hotel.store.collect(7, &way, false, now).unwrap());
    assert_eq!(collect(Way::Box(703, 92), 5), [], "it is not theirs");
    assert_eq!(collect(Way::Box(700, 92), 5), [], "it is in no room");
    // What comes most often is sold out, and then so is the other.
    assert_eq!(collect(Way::Box(701, 92), 5), one("ghost", 1));
    assert_eq!(collect(Way::Box(702, 92), 5), []);
    assert_eq!(there(), "700,702,703");

    assert_eq!(collect(Way::Relic(700, 90), 5), [], "they have no stamps");
    let offers = hotel.store.stamp_offers().unwrap();
    let offers: Vec<_> = offers
        .iter()
        .map(|one| (one.id, one.price, one.amount))
        .collect();
    assert_eq!(offers, [(4, 6, 3), (5, 0, 0)]);
    let buy = |price| {
        hotel
            .store
            .buy_stamps(7, 3, Some(&costs(1000, price)))
            .unwrap()
    };
    assert_eq!(buy(26), None);
    let (paid, stamps) = buy(6).unwrap();
    assert_eq!((paid.unwrap().after, stamps), (19, 3));
    assert_eq!(collect(Way::Relic(700, 90), 51), [], "it is too late");
    assert_eq!(collect(Way::Relic(702, 90), 5), [], "it is in a room");
    assert_eq!(hotel.store.collector(7).unwrap().stamps, 3);
    assert_eq!(collect(Way::Relic(700, 90), 5), one("chair", 1));
    assert_eq!(hotel.store.collector(7).unwrap().stamps, 1);
    assert_eq!(there(), "702,703");
    assert_eq!(hotel.store.relics().unwrap()[0].time, (0, 50));
}

#[test]
fn a_look_is_worn_over_what_somebody_looked_like() {
    let Some(hotel) = Fixture::new() else { return };
    hotel.run(THINGS);
    let give = |user| {
        let way = Way::Given("coat".to_owned());
        hotel
            .store
            .collect(user, &way, false, 5)
            .unwrap()
            .unwrap()
            .tokens[0]
            .id
    };
    let (first, second, other) = (give(7), give(7), give(8));
    let outfits = hotel.store.outfits(7).unwrap();
    assert_eq!(outfits.len(), 2);
    assert_eq!(
        (outfits[0].token, outfits[0].gender),
        (first, Gender::Female)
    );
    assert_eq!(outfits[0].sort, "habbo:avatar");

    let wear = |token, look| hotel.store.put_on(7, token, look, 9).unwrap();
    assert_eq!(wear(other, ("hd-9-9", Gender::Male)), None);
    assert_eq!(hotel.store.outfit(7).unwrap(), None);
    wear(first, ("hd-9-9", Gender::Male)).unwrap();
    assert_eq!(
        hotel.ask("SELECT CONCAT(look, gender) FROM users WHERE id = 7"),
        "hd-1-2F"
    );
    wear(second, ("HD-1-2", Gender::Female)).unwrap();
    let worn = hotel.store.outfit(7).unwrap().unwrap();
    assert_eq!((worn.token, worn.figure.as_str()), (second, "hd-1-2"));
    assert_eq!(worn.before, ("hd-9-9".to_owned(), Gender::Male));
    // They have looked like something else in between.
    wear(first, ("hd-5-5", Gender::Male)).unwrap();
    assert_eq!(hotel.store.outfit(7).unwrap().unwrap().before.0, "hd-5-5");
    hotel
        .store
        .pass_collectibles_on((7, 8), None)
        .unwrap()
        .unwrap();
    assert_eq!(hotel.store.outfit(7).unwrap(), None);
}
