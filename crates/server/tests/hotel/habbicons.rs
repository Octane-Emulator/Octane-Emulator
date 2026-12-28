//! Habbicons, over a connection.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::friend::FriendCare;
use polaris_server::habbicon::{Collection, Found, Icon, Price, Standing};
use polaris_server::purse::{Currency, Purse};
use polaris_server::shop::StoredOffer;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const NEW_THINGS: u16 = 2103;
const BOUGHT: u16 = 869;
const FAILED: u16 = 1404;
const UNAVAILABLE: u16 = 3770;
const HELD_UP: u16 = 9410;
const ONE: u16 = 9463;
const OWN: u16 = 9465;
const CHANGED: u16 = 9466;
const SHOP: u16 = 9467;
const NOTED: u16 = 4902;
const LETTER: u16 = 4904;
const UNSENT: u16 = 4903;

/// Three of one collection, of which the last is the reward for the first two. Everybody has the second.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    let price = |credits| Price {
        credits,
        points: 0,
        currency: 5,
    };
    tables.habbicons.icons = (1..=3)
        .map(|id| Found {
            icon: Icon {
                id,
                name: format!("icon{id}"),
                collection: 7,
                standing: Standing::Missing,
                price: price(4),
            },
            kept: None,
            is_everybodys: id == 2,
            is_available: true,
            is_unseen: false,
        })
        .collect();
    tables.habbicons.collections = vec![Collection {
        id: 7,
        name: "ducks".to_owned(),
        reward: 3,
        price: price(3),
        is_complete: false,
        reward_standing: Standing::Unavailable,
        icons: Vec::new(),
    }];
    tables.money.insert((1, -1), 9);
    with(tables, 1, |account| {
        account.purse = Purse::new([(Currency::CREDITS, 9)]);
    });
}

fn numbers(body: &[u8]) -> Vec<i32> {
    let mut body = PacketReader::new(body);
    std::iter::from_fn(|| body.read_i32().ok()).collect()
}

async fn ask(client: &mut Client, header: u16, what: i32) {
    client.say(header, |body| body.write_i32(what)).await;
}

#[tokio::test]
async fn a_collection_is_bought_claimed_and_liked() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    one.say(9460, |_| ()).await;
    assert_eq!(numbers(&one.until(OWN).await), [1, 2, 2, 0]);
    one.until(SHOP).await;
    ask(&mut one, 9461, 1).await;
    assert_eq!(number(&one.until(ONE).await), 1);

    // The reward is not for sale, nor is what they have.
    for (header, what, why) in [(9462, 3, 1), (9462, 2, 4), (9464, 1, 4), (9463, 8, 1)] {
        ask(&mut one, header, what).await;
        assert_eq!(number(&one.until(FAILED).await), why);
    }
    ask(&mut one, 9463, 7).await;
    assert_eq!(numbers(&one.until(CHANGED).await), [1, 2]);
    assert_eq!(numbers(&one.until(CHANGED).await), [3, 1]);
    assert_eq!(numbers(&one.until(NEW_THINGS).await), [1, 8, 2, 1, 3]);
    one.until(3475).await;
    one.until(BOUGHT).await;
    assert_eq!(world.change(|tables| tables.has(1, -1)), 6);

    ask(&mut one, 9464, 3).await;
    one.until(BOUGHT).await;
    ask(&mut one, 9465, 3).await;
    assert_eq!(numbers(&one.until(CHANGED).await), [3, 3]);
    ask(&mut one, 9466, 3).await;
    assert_eq!(numbers(&one.until(CHANGED).await), [3, 2]);

    // Once they have looked nothing is new any more.
    ask(&mut one, 3493, 8).await;
    let unseen = |tables: &Tables| tables.album_of(1).unseen.len();
    world.wait_for(|tables| unseen(tables) == 0).await;
}

#[tokio::test]
async fn everybody_sees_what_somebody_holds_up() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    ask(&mut one, 9417, 1).await;
    tokio::time::sleep(Duration::from_millis(1020)).await;
    ask(&mut one, 9417, 2).await;
    let told = numbers(&two.until(HELD_UP).await);
    assert_eq!(told[1], 2, "the first is not theirs");
    assert_eq!(numbers(&one.until(OWN).await), [1, 2, 2, 1, 2]);
}

#[tokio::test]
async fn the_shop_and_the_website_give_them_as_well() {
    let world = World::with(|tables| {
        hotel(tables);
        crate::buying::shop(tables);
        let mut offer = StoredOffer {
            icon: 1,
            contents: "0".to_owned(),
            points: 0,
            ..tables.assortment.offers[0].clone()
        };
        (offer.id, offer.finds) = (50, 1050);
        tables.assortment.offers.push(offer);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut buy = async |amount: i32| {
        one.say(3492, |body| {
            for number in [1, 50] {
                body.write_i32(number);
            }
            body.write_string("").unwrap();
            body.write_i32(amount);
        })
        .await;
        tokio::time::sleep(Duration::from_millis(1100)).await;
        one.so_far().await
    };
    let told = buy(1).await;
    assert!(
        told.contains(&CHANGED) && told.contains(&BOUGHT),
        "{told:?}"
    );
    let again = buy(1).await;
    assert!(again.contains(&FAILED), "they have it: {again:?}");
    assert_eq!(world.change(|tables| tables.has(1, -1)), 97);
    assert!(!told.contains(&UNAVAILABLE));

    let give = |user: i32, icon: i32| serde_json::json!({ "user_id": user, "habbicon_id": icon });
    let answer = world.order("givehabbicon", give(1, 1)).await;
    assert_eq!(answer.1, "habbicon already owned");
    let answer = world.order("givehabbicon", give(1, 9)).await;
    assert_eq!(answer.1, "habbicon not found");
    let answer = world.order("givehabbicon", give(3, 1)).await;
    assert_eq!(answer.1, "offline");
}

#[tokio::test]
async fn friends_send_each_other_what_they_have() {
    let house = House {
        friends: FriendCare {
            keeps_log: true,
            ..World::house().friends
        },
        ..World::house()
    };
    let world = World::open(house, |tables| {
        crate::friends::people(&[(1, &[2]), (2, &[1])], crate::friends::nothing)(tables);
        hotel(tables);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    let mut send = async |what: i32, text: &str| {
        one.say(4902, |body| {
            for number in [0, 2, what, 4] {
                body.write_i32(number);
            }
            body.write_string(text).unwrap();
            body.write_string("").unwrap();
        })
        .await;
        tokio::time::sleep(Duration::from_millis(800)).await;
        one.so_far().await
    };
    assert!(send(1, "1").await.contains(&UNSENT), "it is not theirs");
    let told = send(2, "2").await;
    assert!(told.contains(&NOTED) && told.contains(&OWN), "{told:?}");
    two.until(LETTER).await;
}
