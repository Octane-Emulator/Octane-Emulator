//! The marketplace, over a connection.

use std::sync::Arc;

use octane_game::furniture::Kind;
use octane_protocol::PacketReader;
use octane_server::friend::Friend;
use octane_server::house::House;
use octane_server::market::{CollectibleCare, MarketCare, State, Ware};
use octane_server::promise::Promise;
use octane_server::purse::{Currency, Purse};
use octane_server::sample;

use crate::memory::Tables;
use crate::people::{now, with};
use crate::world::{Client, World, number};

const MAY_SELL: u16 = 54;
const REMOVED: u16 = 159;
const CLEARED: u16 = 175;
const EMERALDS: u16 = 652;
const OFFERS: u16 = 680;
const STATS: u16 = 725;
const POSTED: u16 = 1359;
const COLLECTIBLE_BOUGHT: u16 = 1583;
const SETTINGS: u16 = 1823;
const ALL_TAKEN_BACK: u16 = 1949;
const BOUGHT: u16 = 2032;
const NEW_ITEMS: u16 = 2103;
const POINTS: u16 = 2275;
const COLLECTIBLE_STATS: u16 = 2492;
const OUT_OF_DATE: u16 = 3151;
const TAKEN_BACK: u16 = 3264;
const CREDITS: u16 = 3475;
const COLLECTIBLE_POSTED: u16 = 3524;
const ALERT: u16 = 3801;
const OWN_OFFERS: u16 = 3884;
const TOO_POOR: u16 = 3914;
const PRIVATELY_OFFERED: u16 = 10321;
const PRIVATE_OFFERS: u16 = 10323;
const SETBACK: u16 = 1404;

const EMERALD: i32 = 1001;

fn market() -> House {
    let mut house = World::house();
    house.market = MarketCare {
        is_open: true,
        collectibles: CollectibleCare {
            is_on: true,
            ..CollectibleCare::default()
        },
        ..MarketCare::default()
    };
    house
}

/// Users 1 and 2 have 500 credits and 50 emeralds each. User 1 has three boxes, 10 to 12, something that is not sold, 13,
/// and a collectible, 14.
fn people(tables: &mut Tables) {
    let mut kept = sample::article(3);
    kept.is_sellable = false;
    let mut collectible = sample::article(5);
    "nft_cup".clone_into(&mut Arc::make_mut(&mut collectible.definition).name);
    tables
        .catalogue
        .extend([sample::article(2), kept, collectible]);
    for (id, article) in [(10, 2), (11, 2), (12, 2), (13, 3), (14, 5)] {
        let mut item = sample::stored(id, 1);
        item.article = article;
        tables.furniture.insert(id, item);
    }
    for user in [1, 2] {
        let much = [(-1, 500), (EMERALD, 50)];
        with(tables, user, |account| {
            account.may_trade = true;
            account.purse = Purse::new(much.map(|(kind, much)| (Currency::new(kind), much)));
        });
        for (kind, much) in much {
            tables.money.insert((user, kind), much);
        }
    }
}

/// The numbers a packet begins with.
fn numbers(body: &[u8], count: usize) -> Vec<i32> {
    let mut body = PacketReader::new(body);
    (0..count).map(|_| body.read_i32().unwrap()).collect()
}

/// Asks with these numbers.
async fn ask(client: &mut Client, header: u16, with: &[i32]) {
    client
        .say(header, |body| {
            for &number in with {
                body.write_i32(number);
            }
        })
        .await;
}

/// Somebody who has come in, and whose things are known.
async fn come(world: &World, user: i32) -> Client {
    let mut client = world.log_in(user).await;
    ask(&mut client, 2105, &[]).await;
    client.until(OWN_OFFERS).await;
    client
}

/// Asks what somebody has put up for sale: how much they have earned, and each offer with how far it has got.
async fn own(client: &mut Client) -> (i32, Vec<(i32, i32)>) {
    ask(client, 2105, &[]).await;
    read_own(&client.until(OWN_OFFERS).await)
}

/// Reads that, of furniture that stands on the floor.
fn read_own(body: &[u8]) -> (i32, Vec<(i32, i32)>) {
    let mut body = PacketReader::new(body);
    let earned = body.read_i32().unwrap();
    let mut offers = Vec::new();
    for _ in 0..body.read_i32().unwrap() {
        let (id, state) = (body.read_i32().unwrap(), body.read_i32().unwrap());
        // What sort it is, what it looks like, and two things that set it apart from others.
        let _ = [body.read_i32().unwrap(), body.read_i32().unwrap()];
        assert_eq!(body.read_i32().unwrap(), 0);
        assert_eq!(body.read_string().unwrap(), "");
        // The price, how many minutes are left, and nothing; then when it was over, if it is.
        for _ in 0..if state == 1 { 3 } else { 5 } {
            body.read_i32().unwrap();
        }
        offers.push((id, state));
    }
    assert!(body.is_empty());
    (earned, offers)
}

/// Waits as long as it takes until they may change something on the marketplace again.
async fn pause(milliseconds: u64) {
    tokio::time::sleep(std::time::Duration::from_millis(milliseconds + 50)).await;
}

async fn sell(client: &mut Client, item: i32, price: i32) -> i32 {
    ask(client, 3447, &[price, 1, item]).await;
    number(&client.until(POSTED).await)
}

async fn buy(client: &mut Client, offer: i32) -> Vec<i32> {
    ask(client, 1603, &[offer]).await;
    numbers(&client.until(BOUGHT).await, 4)
}

async fn search(client: &mut Client, text: &str) -> i32 {
    client
        .say(2407, |body| {
            body.write_i32(-1);
            body.write_i32(-1);
            body.write_string(text).unwrap();
            body.write_i32(1);
        })
        .await;
    number(&client.until(OFFERS).await)
}

fn owner(tables: &Tables, item: i32) -> i32 {
    tables.furniture[&item].owner
}

#[tokio::test]
async fn something_is_sold_and_paid_for() {
    let world = World::open(market(), people).await;
    let mut seller = come(&world, 1).await;
    let mut buyer = come(&world, 2).await;

    ask(&mut seller, 848, &[]).await;
    assert_eq!(numbers(&seller.until(MAY_SELL).await, 2), [1, 0]);
    ask(&mut seller, 3447, &[150, 1, 10]).await;
    assert_eq!(number(&seller.until(REMOVED).await), 10);
    assert_eq!(seller.before(POSTED).await, [OUT_OF_DATE]);
    assert_eq!(own(&mut seller).await, (0, vec![(1, 1)]));
    assert_eq!(world.change(|tables| owner(tables, 10)), -1);

    assert_eq!(search(&mut buyer, "").await, 1);
    ask(&mut buyer, 1603, &[1]).await;
    let told = buyer.all_before(BOUGHT).await;
    let headers: Vec<u16> = told.iter().map(|(header, _)| *header).collect();
    assert_eq!(headers, [CREDITS, NEW_ITEMS, OUT_OF_DATE]);
    assert_eq!(world.change(|tables| owner(tables, 10)), 2);
    assert_eq!(world.change(|tables| tables.has(2, -1)), 500 - 152);
    pause(1000).await;
    // It is gone, and there is no other.
    assert_eq!(buy(&mut buyer, 1).await, [2, 0, 0, 1]);

    assert_eq!(own(&mut seller).await, (150, vec![(1, 2)]));
    ask(&mut seller, 2650, &[]).await;
    seller.until(CREDITS).await;
    assert_eq!(world.change(|tables| tables.has(1, -1)), 650);
    assert_eq!(own(&mut seller).await, (0, vec![]));
}

#[tokio::test]
async fn a_seller_who_was_away_is_paid_for_what_is_used_up() {
    let world = World::open(market(), |tables| {
        people(tables);
        tables.put_up(1, 10, (1, 150), 1000);
        let kept = tables.market.offers.get_mut(&1).unwrap();
        (kept.offer.state, kept.offer.sold) = (State::Sold, 1001);
        kept.offer.ware = Ware::gone();
        tables.furniture.remove(&10);
    })
    .await;
    let mut seller = come(&world, 1).await;
    assert_eq!(own(&mut seller).await, (150, vec![]));
    ask(&mut seller, 2650, &[]).await;
    seller.until(CREDITS).await;
    assert_eq!(world.change(|tables| tables.has(1, -1)), 650);
    assert_eq!(own(&mut seller).await, (0, vec![]));
}

/// The emulator pays for all of it or for nothing, so whoever has sold for more than can be counted is never paid.
#[tokio::test]
async fn a_seller_is_paid_as_much_as_they_can_have() {
    let world = World::open(market(), |tables| {
        people(tables);
        for (id, item) in [(1, 10), (2, 11), (3, 12)] {
            tables.put_up(id, item, (1, 900_000_000), now());
            tables.market.offers.get_mut(&id).unwrap().offer.state = State::Sold;
        }
    })
    .await;
    let mut seller = come(&world, 1).await;
    assert_eq!(own(&mut seller).await.0, i32::MAX);
    ask(&mut seller, 2650, &[]).await;
    world
        .wait_for(|tables| {
            let claimed = tables.market.offers.values().map(|kept| kept.is_claimed);
            claimed.collect::<Vec<_>>() == [true, true, false]
        })
        .await;
    assert_eq!(own(&mut seller).await.0, 900_000_000);
}

#[tokio::test]
async fn whoever_cannot_have_it_is_told_why() {
    let world = World::open(market(), |tables| {
        people(tables);
        let now = now();
        tables.put_up(1, 10, (1, 600), now);
        tables.put_up(2, 11, (1, 400), now - 200_000);
        tables.put_up(3, 12, (2, 100), now);
        with(tables, 3, |account| account.may_trade = false);
        with(tables, 4, |account| {
            account.may_trade = true;
            account.is_safety_locked = true;
        });
    })
    .await;
    let mut buyer = come(&world, 2).await;
    assert_eq!(buy(&mut buyer, 1).await, [4, 0, 606, 1]);
    pause(1000).await;
    // The second is over, so the first is offered instead. Their own is not.
    assert_eq!(buy(&mut buyer, 2).await, [3, 1, 606, 2]);
    pause(1000).await;
    assert_eq!(buy(&mut buyer, 3).await, [3, 1, 606, 3]);
    pause(1000).await;
    assert_eq!(buy(&mut buyer, 99).await, [2, 0, 0, 99]);
    for user in [3, 4] {
        let mut locked = come(&world, user).await;
        ask(&mut locked, 1603, &[1]).await;
        locked.until(ALERT).await;
        assert_eq!(numbers(&locked.until(BOUGHT).await, 4), [1, 0, 0, 1]);
        // Only who may not trade hears so beforehand.
        ask(&mut locked, 848, &[]).await;
        let answer = if user == 3 { 6 } else { 1 };
        assert_eq!(numbers(&locked.until(MAY_SELL).await, 2), [answer, 0]);
    }
}

#[tokio::test]
async fn where_there_is_no_marketplace_nothing_is_sold() {
    let world = World::with(people).await;
    let mut client = come(&world, 1).await;
    assert_eq!(sell(&mut client, 10, 5).await, 3);
    ask(&mut client, 848, &[]).await;
    assert_eq!(numbers(&client.until(MAY_SELL).await, 2), [2, 0]);
    pause(500).await;
    ask(&mut client, 1603, &[1]).await;
    client.until(ALERT).await;
    assert_eq!(numbers(&client.until(BOUGHT).await, 4), [1, 0, 0, 1]);
    pause(1000).await;
    ask(&mut client, 1228, &[]).await;
    assert_eq!(client.until(ALL_TAKEN_BACK).await, [0; 5]);
    ask(&mut client, 10322, &[]).await;
    assert_eq!(number(&client.until(PRIVATE_OFFERS).await), 0);
    client
        .say(9425, |body| {
            body.write_string("nft_cup").unwrap();
            body.write_i32(9);
        })
        .await;
    // They have only just wanted to take everything back.
    assert!(!client.so_far().await.contains(&COLLECTIBLE_BOUGHT));
}

#[tokio::test]
async fn nobody_sells_what_is_not_sold_or_for_nothing() {
    let world = World::open(market(), people).await;
    let mut client = come(&world, 1).await;
    ask(&mut client, 3447, &[5, 1, 13]).await;
    client.until(SETBACK).await;
    pause(500).await;
    ask(&mut client, 3447, &[0, 1, 10]).await;
    client.until(SETBACK).await;
    pause(500).await;
    // Nothing of theirs is no reason to say anything.
    ask(&mut client, 3447, &[5, 1, 77]).await;
    assert!(!client.so_far().await.contains(&POSTED));
    assert_eq!(world.change(|tables| owner(tables, 10)), 1);
}

#[tokio::test]
async fn several_are_sold_as_long_as_there_are_tokens() {
    let mut house = market();
    house.market.takes_tokens = true;
    (house.market.token_price, house.market.token_batch) = (20, 2);
    let world = World::open(house, people).await;
    let mut client = come(&world, 1).await;
    ask(&mut client, 848, &[]).await;
    assert_eq!(numbers(&client.until(MAY_SELL).await, 2), [4, 0]);
    assert_eq!(sell(&mut client, 10, 5).await, 2);
    pause(500).await;

    ask(&mut client, 1866, &[]).await;
    assert_eq!(client.before(MAY_SELL).await.last(), Some(&CREDITS));
    assert_eq!(world.change(|tables| tables.has(1, -1)), 480);
    pause(1000).await;
    ask(&mut client, 1551, &[30, 1, 4, 10, 11, 11, 12]).await;
    assert_eq!(number(&client.until(POSTED).await), 1);
    assert_eq!(numbers(&client.until(OWN_OFFERS).await, 2), [0, 2]);
    let owners = world.change(|tables| [10, 11, 12].map(|item| owner(tables, item)));
    assert_eq!(owners, [-1, -1, 1]);
    pause(500).await;
    // The third is still theirs, and can be sold with the next token.
    world.change(|tables| tables.market.tokens.insert(1, 1));
    assert_eq!(sell(&mut client, 12, 5).await, 1);
}

#[tokio::test]
async fn tokens_cost_what_somebody_has() {
    let mut house = market();
    (house.market.takes_tokens, house.market.token_price) = (true, 501);
    let world = World::open(house, people).await;
    let mut client = come(&world, 1).await;
    ask(&mut client, 1866, &[]).await;
    client.until(TOO_POOR).await;
}

#[tokio::test]
async fn what_nobody_has_bought_is_taken_back() {
    let world = World::open(market(), |tables| {
        people(tables);
        tables.put_up(1, 10, (1, 60), now());
        tables.put_up(2, 11, (1, 60), now() - 200_000);
        tables.put_up(3, 12, (1, 60), now());
    })
    .await;
    let mut seller = come(&world, 1).await;
    ask(&mut seller, 434, &[1]).await;
    assert_eq!(seller.until(TAKEN_BACK).await, [0, 0, 0, 1, 1]);
    assert_eq!(seller.hear(2).await, [NEW_ITEMS, OUT_OF_DATE]);
    pause(500).await;
    // The one that is over is not among those that are taken back with all others.
    ask(&mut seller, 1228, &[]).await;
    let all = seller.until(ALL_TAKEN_BACK).await;
    assert_eq!(numbers(&all, 2), [1, 3]);
    assert_eq!(own(&mut seller).await, (0, vec![(2, 3)]));
    pause(2000).await;
    ask(&mut seller, 2058, &[3]).await;
    assert_eq!(seller.until(CLEARED).await, [1]);
    assert_eq!(numbers(&seller.until(OWN_OFFERS).await, 2), [0, 0]);
    let owners = world.change(|tables| [10, 11, 12].map(|item| owner(tables, item)));
    assert_eq!(owners, [1; 3]);
    pause(2000).await;
    ask(&mut seller, 2058, &[1]).await;
    assert_eq!(seller.until(CLEARED).await, [0]);
}

#[tokio::test]
async fn a_promise_ends_when_its_statue_is_put_up_for_sale() {
    let world = World::open(market(), |tables| {
        people(tables);
        for article in &mut tables.catalogue {
            let definition = Arc::make_mut(&mut article.definition);
            definition.kind = Kind::named("achievement_resolution");
        }
        for (item, state) in [
            (10, "1\tA\tada\t1-1-2026\t2000000000"),
            (11, "2\tA\tada\t1-1-2026\t5"),
        ] {
            state.clone_into(&mut tables.furniture.get_mut(&item).unwrap().state);
            let promise = Promise {
                item,
                user: 1,
                achievement: item,
                level: 1,
                badge: "A".to_owned(),
                since: 1,
                until: 2_000_000_000,
                kept_at: 0,
            };
            tables.promises.0.insert(item, promise);
        }
    })
    .await;
    let mut seller = come(&world, 1).await;
    for item in [10, 11] {
        assert_eq!(sell(&mut seller, item, 60).await, 1);
        pause(500).await;
    }
    world.change(|tables| {
        assert!(tables.promises.0.is_empty());
        // What was kept stays on it.
        let states = [10, 11].map(|item| tables.furniture[&item].state.as_str());
        assert_eq!(states, ["0\tACH_0\t\t\t0", "2\tA\tada\t1-1-2026\t5"]);
    });
}

#[tokio::test]
async fn what_is_sold_is_not_taken_back() {
    let world = World::open(market(), |tables| {
        people(tables);
        tables.put_up(1, 10, (1, 60), now());
    })
    .await;
    let mut seller = come(&world, 1).await;
    // Another hotel over the same database has sold it.
    world.change(|tables| {
        let kept = tables.market.offers.get_mut(&1).unwrap();
        kept.offer.state = State::Sold;
    });
    ask(&mut seller, 434, &[1]).await;
    assert_eq!(seller.until(TAKEN_BACK).await, [0, 0, 0, 1, 0]);
    assert_eq!(own(&mut seller).await.1, [(1, 1)]);
}

#[tokio::test]
async fn a_search_for_nothing_is_kept_until_something_changes() {
    let world = World::open(market(), |tables| {
        people(tables);
        tables.put_up(1, 10, (1, 60), now());
    })
    .await;
    let mut client = come(&world, 1).await;
    let searches = || world.change(|tables| tables.market.searches);
    for (text, asked) in [("", 1), ("", 1), ("box", 2), ("", 2)] {
        assert_eq!(search(&mut client, text).await, 1);
        assert_eq!(searches(), asked);
        pause(500).await;
    }
    assert_eq!(sell(&mut client, 11, 5).await, 1);
    assert_eq!(search(&mut client, "").await, 2);
    assert_eq!(searches(), 3);
}

#[tokio::test]
async fn something_is_offered_to_a_friend_alone() {
    let mut house = market();
    house.market.has_private_offers = true;
    let world = World::open(house, |tables| {
        people(tables);
        with(tables, 3, |account| account.may_trade = true);
        with(tables, 1, |account| {
            let friend = Friend::new(&sample::account(2));
            account.friends.friends.insert(2, friend);
        });
    })
    .await;
    let mut seller = come(&world, 1).await;
    let mut friend = come(&world, 2).await;
    let mut stranger = come(&world, 3).await;
    // Whoever has come in has used their ticket up, which is where people are looked up here.
    world.change(|tables| [1, 2, 3].map(|user| with(tables, user, |_| {})));
    for (item, price, name, answer) in [
        (10, 40, "nobody", 2),
        (10, 40, " ", 2),
        (10, 40, "user-1", 3),
        (10, 40, "user-3", 3),
        (13, 40, "user-2", 4),
        (10, 0, "user-2", 5),
        (10, 40, " user-2 ", 0),
    ] {
        seller
            .say(10320, |body| {
                body.write_i32(item);
                body.write_i32(price);
                body.write_string(name).unwrap();
            })
            .await;
        let told = seller.until(PRIVATELY_OFFERED).await;
        assert_eq!(number(&told), answer, "{item} for {price} to {name}");
        pause(500).await;
    }
    ask(&mut friend, 10322, &[]).await;
    let told = friend.until(PRIVATE_OFFERS).await;
    assert_eq!(numbers(&told, 5), [1, 1, 41, 1, 1002]);
    assert_eq!(search(&mut stranger, "").await, 0);
    assert_eq!(buy(&mut stranger, 1).await, [2, 0, 0, 1]);
    assert_eq!(buy(&mut friend, 1).await, [1, 0, 41, 1]);
}

#[tokio::test]
async fn a_collectible_is_paid_for_at_once() {
    let world = World::open(market(), people).await;
    let mut seller = come(&world, 1).await;
    let mut buyer = come(&world, 2).await;
    // It is no collectible, and then one that does not hang on a wall.
    for (with, answer) in [([1, 10, 40], 2), ([2, 14, 40], 2), ([1, 14, 40], 1)] {
        ask(&mut seller, 2346, &with).await;
        let told = seller.until(COLLECTIBLE_POSTED).await;
        assert_eq!(number(&told), answer);
        pause(500).await;
    }
    let buys = async |client: &mut Client, price: i32| {
        client
            .say(9425, |body| {
                body.write_string("nft_cup").unwrap();
                body.write_i32(price);
            })
            .await;
        let before = client.before(COLLECTIBLE_BOUGHT);
        before.await
    };
    ask_how_it_sells(&mut buyer).await;
    buys(&mut buyer, 39).await;
    assert_eq!(world.change(|tables| owner(tables, 14)), -1);
    pause(500).await;
    let told = buys(&mut buyer, 40).await;
    assert_eq!(told, [NEW_ITEMS, OUT_OF_DATE, POINTS, EMERALDS]);
    let has = |user| world.change(|tables| tables.has(user, EMERALD));
    assert_eq!((has(1), has(2)), (88, 10));
    assert_eq!(number(&seller.until(POINTS).await), 88);
    assert_eq!(number(&seller.until(EMERALDS).await), 88);
    // It has been paid for, so there is nothing to fetch, and it goes when what is sold is cleared away.
    ask(&mut seller, 2105, &[]).await;
    assert_eq!(numbers(&seller.until(OWN_OFFERS).await, 4), [0, 1, 1, 2]);
    ask(&mut seller, 2058, &[2]).await;
    assert_eq!(seller.until(CLEARED).await, [1]);
    assert_eq!(numbers(&seller.until(OWN_OFFERS).await, 2), [0, 0]);
}

/// Asks how a collectible sells.
async fn ask_how_it_sells(client: &mut Client) {
    client
        .say(2706, |body| body.write_string("nft_cup").unwrap())
        .await;
    let told = client.until(COLLECTIBLE_STATS).await;
    assert_eq!(numbers(&told, 6), [0, 1, 30, 0, 40, 40]);
}

#[tokio::test]
async fn it_is_said_how_something_sells_and_what_is_settled() {
    let world = World::open(market(), |tables| {
        people(tables);
        tables.put_up(1, 10, (1, 60), now());
        tables.put_up(2, 11, (1, 90), now());
    })
    .await;
    let mut client = come(&world, 2).await;
    ask(&mut client, 3288, &[1, 1002]).await;
    let told = numbers(&client.until(STATS).await, 8);
    assert_eq!(told, [0, 2, 30, 0, 1, 1002, 61, 60]);
    ask(&mut client, 2597, &[]).await;
    let told = client.until(SETTINGS).await;
    assert_eq!(numbers(&told[1..], 3), [1, 1, 5]);
}
