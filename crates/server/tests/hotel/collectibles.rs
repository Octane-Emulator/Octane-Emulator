//! Coming by collectibles, wearing them and passing them on.

use std::sync::Arc;
use std::time::Duration;

use octane_game::room::profile::Gender;
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::collectible::{
    Collection, CollectorCare, LevelReward, Product, Relic, StampOffer, kind,
};
use octane_server::purse::{Currency, Purse};
use octane_server::sample;

use crate::memory::Tables;
use crate::people::{grant, rooms, talk, text, with};
use crate::world::{Client, World, number};

const WALLETS: u16 = 400;
const EMERALDS: u16 = 652;
const SILVER: u16 = 2458;
const STANDING: u16 = 1789;
const SETS: u16 = 9420;
const SET_CLAIMED: u16 = 501;
const SHOP: u16 = 3495;
const BOUGHT: u16 = 169;
const CHANGED: u16 = 1475;
const PASSED_ON: u16 = 2595;
const LEVELS_CLAIMED: u16 = 3720;
const BOX_OPENED: u16 = 3374;
const BOX_ANSWER: u16 = 2692;
const NOT_REDEEMED: u16 = 9424;
const STAMPS: u16 = 9422;
const MINTED: u16 = 9421;
const OUTFITS: u16 = 2236;
const OUTFIT: u16 = 350;
const WORN: u16 = 10305;
const WARDROBE: u16 = 1450;
const LOOKS_LIKE: u16 = 2429;
const POINTS: u16 = 2275;
const GONE_FROM_ROOM: u16 = 2703;
const GONE: u16 = 159;
const WHISPERED: u16 = 2704;

/// What stands in room 1: a box of user 2's, one of user 1's, what is worth 50 emeralds, and what is worth none.
const BOX: i32 = 5;
const OTHERS_BOX: i32 = 6;
const EMERALD: i32 = 7;
const CHAIR: i32 = 8;
const OTHERS_EMERALD: i32 = 9;

fn product(code: &str, kind: i32, score: i32) -> Product {
    Product {
        code: code.to_owned(),
        kind,
        thing: "1".to_owned(),
        score,
        limit: -1,
        ..Product::default()
    }
}

/// User 2 has 100 emeralds, 50 silver and a thing that can become a relic. A chair and a coat make a set.
fn hub(tables: &mut Tables) {
    rooms(tables);
    let called = |id, name: &str| {
        let mut article = sample::article(id);
        name.clone_into(&mut Arc::make_mut(&mut article.definition).name);
        article
    };
    tables.catalogue = vec![
        called(1, "chair"),
        called(2, "box"),
        called(3, "nft_emerald_50"),
        called(4, "relic"),
    ];
    tables.furniture.insert(21, sample::stored(21, 2));
    tables.furniture.get_mut(&21).unwrap().article = 4;
    for (id, article, owner) in [
        (BOX, 2, 2),
        (OTHERS_BOX, 2, 1),
        (EMERALD, 3, 2),
        (CHAIR, 1, 2),
        (OTHERS_EMERALD, 3, 1),
    ] {
        let mut item = sample::stored(id, owner);
        item.article = article;
        (item.place.room, item.place.x, item.place.y) = (1, 1 + id % 3, 1);
        tables.furniture.insert(id, item);
    }
    let cabinet = &mut tables.cabinet;
    let in_set = |product: Product| Product {
        collection: Some("one".to_owned()),
        ..product
    };
    cabinet.products = vec![
        in_set(Product {
            price: 30,
            is_sold: true,
            limit: 2,
            ..product("chair", kind::FLOOR, 10)
        }),
        in_set(Product {
            parts: vec![210],
            ..product("coat", kind::CLOTHING, 5)
        }),
        product("pin", 9, 1),
    ];
    cabinet.collections = vec![Collection {
        id: "one".to_owned(),
        name: "One".to_owned(),
        score: 100,
        reward: Some("pin".to_owned()),
        ..Collection::default()
    }];
    cabinet.rewards = vec![LevelReward {
        id: 1,
        level: 2,
        product: "pin".to_owned(),
        times: 2,
        time: (0, 0),
    }];
    cabinet.relics = vec![Relic {
        article: 4,
        product: "pin".to_owned(),
        price: 2,
        time: (0, i64::from(i32::MAX)),
    }];
    cabinet.offers = vec![StampOffer {
        id: 3,
        product: String::new(),
        price: 20,
        amount: 5,
    }];
    cabinet.boxes.insert(2, vec![("coat".to_owned(), 1)]);
    cabinet.looks.push((
        "coat".to_owned(),
        "hd-1-2.ch-210-66".to_owned(),
        Gender::Female,
    ));
    for (currency, amount) in [(1001, 100), (1000, 50)] {
        tables.money.insert((2, currency), amount);
    }
    with(tables, 2, |account| {
        account.purse = Purse::new([(Currency::new(1001), 100), (Currency::new(1000), 50)]);
        account.may_trade = true;
    });
}

fn house() -> House {
    House {
        collectibles: CollectorCare {
            is_on: true,
            step: 10,
            ..CollectorCare::default()
        },
        ..World::house()
    }
}

async fn open() -> World {
    World::open(house(), hub).await
}

async fn ask(client: &mut Client, header: u16, strings: &[&str]) {
    client
        .say(header, |body| {
            for text in strings {
                body.write_string(text).unwrap();
            }
        })
        .await;
}

/// Waits until the same thing may be asked again.
async fn pass_time(milliseconds: u64) {
    tokio::time::sleep(Duration::from_millis(milliseconds)).await;
}

async fn about(client: &mut Client, header: u16, item: i32) {
    client.say(header, |body| body.write_i32(item)).await;
}

/// Score, highest score and level.
async fn standing(client: &mut Client) -> [i32; 3] {
    let told = client.until(STANDING).await;
    let mut body = PacketReader::new(&told);
    [(); 3].map(|()| body.read_i32().unwrap())
}

#[tokio::test]
async fn without_collectibles_nothing_is_answered() {
    let mut house = house();
    house.collectibles.is_on = false;
    let world = World::open(house, hub).await;
    let mut client = world.log_in(2).await;
    for header in [3702, 1762, 9421, 1119, 1606, 2371, 1133, 3206, 3810, 3836] {
        client.say(header, |_| {}).await;
    }
    ask(&mut client, 1542, &["chair", ""]).await;
    world.change(|tables| assert_eq!(tables.cabinet.tokens, []));
    let heard = client.so_far().await;
    assert!(
        !heard
            .iter()
            .any(|told| [WALLETS, SHOP, BOUGHT].contains(told)),
        "{heard:?}"
    );
}

#[tokio::test]
async fn somebody_buys_until_there_are_no_more() {
    let world = open().await;
    let mut client = world.log_in(2).await;
    client.say(3702, |_| {}).await;
    assert_eq!(text(&mut client, WALLETS).await, "hotel-2");
    assert_eq!(number(&client.until(EMERALDS).await), 100);
    assert_eq!(number(&client.until(SILVER).await), 50);

    ask(&mut client, 1542, &["chair", "hotel-2"]).await;
    let price = client.until(POINTS).await;
    assert_eq!(price, [0, 0, 0, 70, 0xff, 0xff, 0xff, 0xe2, 0, 0, 3, 0xe9]);
    let changed = client.until(CHANGED).await;
    assert_eq!(number(&changed), 1);
    assert_eq!(standing(&mut client).await, [10, 10, 2]);
    assert_eq!(client.until(BOUGHT).await, [0, 0]);
    assert_eq!(number(&client.until(EMERALDS).await), 70);
    let shop = client.until(SHOP).await;
    let mut shop = PacketReader::new(&shop);
    assert_eq!(shop.read_i32(), Ok(1));
    assert_eq!(shop.read_string().unwrap(), "chair");
    assert_eq!(shop.read_i32(), Ok(30));
    assert_eq!((shop.read_bool(), shop.read_bool()), (Ok(false), Ok(false)));
    assert_eq!((shop.read_i32(), shop.read_i32()), (Ok(2), Ok(1)));
    world.change(|tables| assert_eq!(tables.furniture[&7000].article, 1));

    // Not for somebody else's wallet, not what is not for sale, and not more than there are.
    for (code, wallet, right) in [
        ("chair", "hotel-1", 1),
        ("coat", "", 1),
        ("chair", "", 0),
        ("chair", "", 1),
    ] {
        pass_time(1010).await;
        ask(&mut client, 1542, &[code, wallet]).await;
        assert_eq!(client.until(BOUGHT).await, [0, right], "{code} {wallet}");
    }
    world.change(|tables| assert_eq!(tables.money[&(2, 1001)], 40));
}

#[tokio::test]
async fn whoever_is_locked_buys_nothing() {
    let world = World::open(house(), |tables| {
        hub(tables);
        with(tables, 2, |account| account.is_safety_locked = true);
    })
    .await;
    let _other = world.log_in(1).await;
    let mut client = world.log_in(2).await;
    ask(&mut client, 1542, &["chair", ""]).await;
    assert_eq!(client.until(BOUGHT).await, [0, 1]);
    world.change(|tables| {
        assert_eq!(tables.money[&(2, 1001)], 100);
        tables.cabinet.mint(2, "chair");
    });
    ask(&mut client, 1857, &["user-1"]).await;
    assert_eq!(client.until(PASSED_ON).await, [0, 3]);
}

#[tokio::test]
async fn sets_and_levels_are_rewarded() {
    let world = open().await;
    let mut client = world.log_in(2).await;
    ask(&mut client, 9420, &["one", ""]).await;
    let told = client.until(SET_CLAIMED).await;
    assert_eq!(told, [0, 3, b'o', b'n', b'e', 0, 0, 0]);
    world.change(|tables| {
        tables.cabinet.mint(2, "chair");
        tables.cabinet.mint(2, "coat");
    });
    ask(&mut client, 3361, &["hotel-2"]).await;
    assert_eq!(standing(&mut client).await, [115, 115, 12]);
    pass_time(1010).await;
    ask(&mut client, 9420, &["one", ""]).await;
    assert_eq!(standing(&mut client).await, [116, 116, 12]);
    let told = client.until(SET_CLAIMED).await;
    assert_eq!(told.last(), Some(&1));

    for right in [0, 1] {
        pass_time(2010).await;
        client.say(3836, |_| {}).await;
        assert_eq!(client.until(LEVELS_CLAIMED).await, [0, right]);
    }
    world.change(|tables| assert_eq!(tables.cabinet.tokens.len(), 5));
    ask(&mut client, 1656, &["hotel-1"]).await;
    assert_eq!(client.until(SETS).await, [0; 4]);
}

#[tokio::test]
async fn a_box_in_the_room_is_opened_for_everybody_to_see() {
    let world = open().await;
    let mut client = world.log_in(2).await;
    about(&mut client, 1489, BOX).await;
    assert_eq!(
        client.until(BOX_ANSWER).await,
        [0, 1],
        "they are in no room"
    );
    let mut other = world.log_in(1).await;
    for person in [&mut client, &mut other] {
        person.go_to(1).await;
    }
    for item in [OTHERS_BOX, 99, CHAIR] {
        pass_time(1010).await;
        about(&mut client, 1489, item).await;
        assert_eq!(client.until(BOX_ANSWER).await, [0, 1], "{item}");
    }
    pass_time(1010).await;
    about(&mut client, 1489, BOX).await;
    let gone = other.until(GONE_FROM_ROOM).await;
    let mut gone = PacketReader::new(&gone);
    assert_eq!(gone.read_string().unwrap(), "5");
    assert_eq!((gone.read_bool(), gone.read_i32()), (Ok(false), Ok(2)));
    for state in [0, 1] {
        let told = other.until(BOX_OPENED).await;
        assert_eq!(told[..6], [0, state, 0, 0, 0, 2]);
    }
    // It is clothing, which they may wear from now on.
    let parts = [1, 210, 0, 0].map(i32::to_be_bytes).concat();
    assert_eq!(client.until(WARDROBE).await, parts);
    assert_eq!(client.until(BOX_ANSWER).await, [0, 0]);
    world.change(|tables| {
        assert!(!tables.furniture.contains_key(&BOX));
        assert_eq!(tables.cabinet.tokens[0].1.product, "coat");
    });
}

#[tokio::test]
async fn emeralds_are_had_for_furniture() {
    let world = open().await;
    let mut client = world.log_in(2).await;
    client.go_to(1).await;
    for (item, right) in [(CHAIR, 1), (OTHERS_EMERALD, 2)] {
        pass_time(1010).await;
        about(&mut client, 121, item).await;
        let told = client.until(NOT_REDEEMED).await;
        assert_eq!(told, [0, 0, 0, u8::try_from(item).unwrap(), 0, right]);
    }
    pass_time(1010).await;
    about(&mut client, 121, EMERALD).await;
    assert_eq!(number(&client.until(EMERALDS).await), 150);
    world.change(|tables| {
        assert!(!tables.furniture.contains_key(&EMERALD));
        assert_eq!(tables.money[&(2, 1001)], 150);
    });
}

#[tokio::test]
async fn furniture_becomes_a_relic_for_stamps() {
    let world = open().await;
    let mut client = world.log_in(2).await;
    let mint = async |client: &mut Client, item: i32| {
        pass_time(1010).await;
        client
            .say(3779, |body| {
                body.write_i32(item);
                body.write_string("").unwrap();
            })
            .await;
    };
    client.say(3150, |_| {}).await;
    client.until(994).await;
    for item in [99, 21] {
        mint(&mut client, item).await;
        assert_eq!(client.until(MINTED).await, [0, 0], "{item}");
    }
    for (offer, right) in [(4, 1), (3, 0)] {
        pass_time(1010).await;
        client
            .say(189, |body| {
                body.write_i32(offer);
                body.write_string("").unwrap();
            })
            .await;
        assert_eq!(client.until(BOUGHT).await, [0, right]);
    }
    assert_eq!(number(&client.until(STAMPS).await), 5);
    assert_eq!(number(&client.until(SILVER).await), 30);
    // It was still theirs.
    mint(&mut client, 21).await;
    assert_eq!(number(&client.until(GONE).await), 21);
    assert_eq!(client.until(MINTED).await, [0, 1]);
    assert_eq!(number(&client.until(STAMPS).await), 3);
    world.change(|tables| assert!(!tables.furniture.contains_key(&21)));
}

#[tokio::test]
async fn what_is_rented_becomes_no_relic() {
    let world = World::open(house(), |tables| {
        hub(tables);
        tables.furniture.get_mut(&21).unwrap().rented_until = Some(i64::from(i32::MAX));
        tables.cabinet.relics[0].price = 0;
    })
    .await;
    let mut client = world.log_in(2).await;
    client.say(3150, |_| {}).await;
    client.until(994).await;
    pass_time(1010).await;
    client
        .say(3779, |body| {
            body.write_i32(21);
            body.write_string("").unwrap();
        })
        .await;
    assert_eq!(client.until(MINTED).await, [0, 0]);
    world.change(|tables| assert!(tables.furniture.contains_key(&21)));
}

#[tokio::test]
async fn everything_is_passed_on_for_a_fee() {
    let world = World::open(house(), |tables| {
        hub(tables);
        for code in ["chair", "coat"] {
            tables.cabinet.mint(2, code);
        }
    })
    .await;
    let mut other = world.log_in(1).await;
    let mut client = world.log_in(2).await;
    client.say(9421, |_| {}).await;
    assert_eq!(number(&client.until(3909).await), 20);
    for (name, right) in [
        ("nobody", 2),
        (" ", 2),
        ("user-2", 4),
        (" user-1 ", 0),
        ("user-1", 1),
    ] {
        pass_time(2010).await;
        ask(&mut client, 1857, &[name]).await;
        let told = client.until(PASSED_ON).await;
        assert_eq!(told, [0, right], "{name}");
    }
    assert_eq!(number(&other.until(CHANGED).await), 2);
    assert_eq!(standing(&mut other).await, [115, 115, 12]);
    assert_eq!(
        number(&other.until(WARDROBE).await),
        1,
        "they may wear the coat"
    );
    world.change(|tables| {
        assert!(tables.cabinet.tokens.iter().all(|(owner, _)| *owner == 1));
        assert_eq!(tables.money[&(2, 1000)], 30);
    });
}

#[tokio::test]
async fn whoever_may_not_trade_passes_nothing_on() {
    let world = World::open(house(), |tables| {
        hub(tables);
        tables.cabinet.mint(2, "chair");
        with(tables, 2, |account| account.may_trade = false);
    })
    .await;
    let mut client = world.log_in(2).await;
    ask(&mut client, 1857, &["user-1"]).await;
    assert_eq!(client.until(PASSED_ON).await, [0, 5]);
}

#[tokio::test]
async fn a_look_is_put_on_and_everybody_sees_what_is_worn() {
    let world = World::open(house(), |tables| {
        hub(tables);
        tables.cabinet.mint(2, "coat");
    })
    .await;
    let mut client = world.log_in(2).await;
    let mut other = world.log_in(1).await;
    for person in [&mut client, &mut other] {
        person.go_to(1).await;
    }
    client.say(3206, |_| {}).await;
    assert_eq!(number(&client.until(OUTFITS).await), 1);
    // Not what is not theirs, and nothing is said of it.
    ask(&mut client, 133, &["101"]).await;
    pass_time(1010).await;
    ask(&mut client, 133, &["100"]).await;
    assert_eq!(text(&mut client, LOOKS_LIKE).await, "hd-1-2.ch-210-66");
    client.say(3810, |_| {}).await;
    let worn = client.until(OUTFIT).await;
    let mut worn = PacketReader::new(&worn);
    assert_eq!(worn.read_string().unwrap(), "100");
    assert_eq!(worn.read_string().unwrap(), "hd-180-1");
    assert_eq!(worn.read_string().unwrap(), "M");

    let told = other.until(3920).await;
    assert!(String::from_utf8_lossy(&told).contains("hd-1-2.ch-210-66"));
    about(&mut other, 10304, 9).await;
    pass_time(260).await;
    about(&mut other, 10304, number(&told)).await;
    let worn = other.until(WORN).await;
    let mut body = PacketReader::new(&worn);
    assert_eq!(body.read_i32(), Ok(number(&told)));
    assert_eq!((body.read_i32(), body.read_bool()), (Ok(1), Ok(true)));
}

#[tokio::test]
async fn the_staff_give_collectibles() {
    let world = World::open(house(), |tables| {
        hub(tables);
        with(tables, 1, |account| grant(account, "cmd_give_collectible"));
    })
    .await;
    let mut staff = world.log_in(1).await;
    let mut client = world.log_in(2).await;
    staff.go_to(1).await;
    for (typed, right) in [
        ("user-2", "Usage: :givecollectible <user> <product>"),
        ("nobody coat", "There is no user called nobody."),
        (
            "user-2 hat",
            "There is no collectible product hat, or its mint limit is reached.",
        ),
        ("user-2 coat", "user-2 got collectible coat #1."),
    ] {
        talk(&mut staff, &format!(":givecollectible {typed}")).await;
        let told = staff.until(WHISPERED).await;
        let mut told = PacketReader::new(&told);
        told.read_i32().unwrap();
        assert_eq!(told.read_string().unwrap(), right);
    }
    assert_eq!(number(&client.until(CHANGED).await), 1);
    assert_eq!(number(&client.until(OUTFITS).await), 1);
}
