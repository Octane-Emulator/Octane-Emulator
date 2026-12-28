//! Furniture, pets, bots and collectibles that a website has given to people.

use std::sync::Arc;

use polaris_game::furniture::Gift;
use polaris_game::room::pet::Species;
use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::collectible::{CollectorCare, Product};
use polaris_server::furniture::{Article, Make, Sort};
use polaris_server::sample;
use polaris_server::shop::{Assortment, StoredOffer, StoredPage, Wrapping};
use serde_json::json;

use crate::memory::Tables;
use crate::people::rooms;
use crate::world::{World, number};

const STANDING: u16 = 1789;
const COLLECTED: u16 = 1475;
const NEW: u16 = 2103;
const OUT_OF_DATE: u16 = 3151;
const PET: u16 = 2101;
const BOT: u16 = 1352;

fn called(id: i32, name: &str) -> Article {
    let mut article = sample::article(id);
    name.clone_into(&mut Arc::make_mut(&mut article.definition).name);
    article
}

/// A chair, a badge, a trophy, a cabinet, food and a box, and an offer of two chairs and a poster.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    tables.catalogue = vec![
        called(1, "chair"),
        Article {
            sort: Sort::Badge,
            ..called(2, "ACH_1")
        },
        Article {
            make: Make::Engraved,
            ..called(3, "trophy")
        },
        Article {
            make: Make::BadgeDisplay,
            ..called(4, "cabinet")
        },
        Article {
            is_for_pets: true,
            is_giftable: false,
            ..called(5, "food")
        },
        called(6, "present"),
        called(7, "a0 pet0"),
        Article {
            make: Make::Guild,
            ..called(8, "throne")
        },
    ];
    let offer = |id, contents: &str| StoredOffer {
        id,
        contents: contents.to_owned(),
        page: 1,
        amount: 1,
        ..StoredOffer::default()
    };
    tables.assortment = Assortment {
        pages: vec![StoredPage {
            id: 1,
            parent: -1,
            layout: "default_3x3".to_owned(),
            min_rank: 1,
            is_visible: true,
            is_enabled: true,
            ..StoredPage::default()
        }],
        offers: vec![
            offer(1, "1:2;5:1"),
            offer(2, "1;2"),
            offer(3, "8"),
            StoredOffer {
                edition: 5,
                ..offer(4, "1")
            },
        ],
        wrapping: Wrapping {
            paper: vec![(50, 1)],
            boxes: vec![(60, 6)],
        },
        ..Assortment::default()
    };
    tables.species = vec![Species::default()];
    for (name, says) in [
        ("error.cmd_gift.not_a_number", "which?"),
        ("error.cmd_gift.not_found", "no %itemid%"),
        ("error.cmd_gift.user_not_found", "no user %username%"),
        ("succes.cmd_gift", "%itemname% for %username%"),
    ] {
        let name = format!("commands.{name}");
        tables.texts.insert(name, says.to_owned());
    }
    tables.cabinet.products = vec![Product {
        code: "chair".to_owned(),
        kind: 1,
        thing: "1".to_owned(),
        score: 5,
        limit: 2,
        ..Product::default()
    }];
}

fn told(status: u8, message: &str) -> (u8, String) {
    (status, message.to_owned())
}

/// What somebody has in the end, by the pieces they are copies of, and the states of those.
fn has(tables: &Tables, user: i32) -> Vec<(i32, String)> {
    let theirs = tables.furniture.values().filter(|it| it.owner == user);
    theirs.map(|it| (it.article, it.state.clone())).collect()
}

#[tokio::test]
async fn furniture_comes_all_at_once() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let before = world.change(|tables| has(tables, 1).len());
    let chairs = json!({"user_id": 1, "item_name": "Chair", "amount": 3});
    assert_eq!(world.order("givefurni", chairs).await, told(0, ""));
    let new = one.until(NEW).await;
    let mut new = PacketReader::new(&new);
    let head = [(); 3].map(|()| new.read_i32().unwrap());
    assert_eq!(head, [1, 1, 3], "one packet for all of them");
    one.until(OUT_OF_DATE).await;
    assert_eq!(world.change(|tables| has(tables, 1).len()), before + 3);

    let set = json!({"user_id": 1, "catalog_item_id": 1, "amount": 2});
    assert_eq!(world.order("givecatalogitem", set).await, told(0, ""));
    let new = one.until(NEW).await;
    let mut new = PacketReader::new(&new);
    let head = [(); 3].map(|()| new.read_i32().unwrap());
    assert_eq!(head, [1, 1, 6]);

    let food = json!({"user_id": 2, "itemid": 5});
    assert_eq!(world.order("givepetitem", food).await, told(0, "offline"));
}

#[tokio::test]
async fn not_everything_there_is_can_be_given() {
    let world = World::with(hotel).await;
    let give = |key: &'static str, item: i32| {
        let data = json!({"user_id": 2, "itemid": item, "badge": "A", "catalog_item_id": item});
        world.order(key, data)
    };
    for (key, item, why) in [
        ("givefurni", 2, "item is not furni"),
        ("givefurni", 7, "item is not furni"),
        ("givefurni", 99, "item not found"),
        ("givepetitem", 1, "item is not a pet item"),
        ("givetrophy", 1, "item is not a trophy"),
        ("givebadgedisplay", 3, "item is not a badge display"),
        ("givecatalogitem", 2, "catalog item holds more than furni"),
        ("givecatalogitem", 3, "group furni cannot be given"),
        (
            "givecatalogitem",
            4,
            "limited catalog items cannot be given",
        ),
        ("givecatalogitem", 9, "catalog item not found"),
        ("sendgift", 0, "which?"),
        ("sendgift", 5, "no 5"),
        ("givecollectible", 1, "invalid product"),
    ] {
        assert_eq!(give(key, item).await, told(1, why), "{key} {item}");
    }
    let many = json!({"user_id": 2, "catalog_item_id": 1, "amount": 34});
    let too_many = told(1, "amount exceeds rcon grant ceiling");
    assert_eq!(world.order("givecatalogitem", many).await, too_many);
    let nobody = json!({"user_id": 100, "itemid": 1});
    assert_eq!(
        world.order("givefurni", nobody.clone()).await,
        told(2, "user not found")
    );
    assert_eq!(
        world.order("sendgift", nobody).await,
        told(2, "no user 100")
    );
    // Whether there is somebody who is not here is not known any more; user 2 is here.
    let _two = world.log_in(2).await;
    world.change(|tables| tables.is_down = true);
    assert_eq!(give("givefurni", 1).await, told(4, "failed to give furni"));
    assert_eq!(give("sendgift", 1).await, told(4, "failed to create gift"));
}

#[tokio::test]
async fn a_name_and_a_day_are_on_a_trophy() {
    let world = World::with(hotel).await;
    let trophy = json!({"user_id": 2, "itemid": 3, "text": " Well done "});
    assert_eq!(world.order("givetrophy", trophy).await, told(0, "offline"));
    let cabinet = json!({"user_id": 2, "itemid": 4, "badge": "ACH_1"});
    assert_eq!(
        world.order("givebadgedisplay", cabinet).await,
        told(0, "offline")
    );
    let made = world.change(|tables| has(tables, 2));
    let state = |article: i32| {
        let mut made = made.iter().filter(|(of, _)| *of == article);
        let parts = made.next().unwrap().1.split('\t');
        parts.map(str::to_owned).collect::<Vec<_>>()
    };
    for (article, last) in [(3, "Well done"), (4, "ACH_1")] {
        let state = state(article);
        assert_eq!((state[0].as_str(), state[2].as_str()), ("user-2", last));
        assert_eq!(state[1].split('-').count(), 3);
    }
}

#[tokio::test]
async fn a_present_is_from_the_hotel() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let chair = json!({"user_id": 1, "itemid": 1, "message": "for\tyou"});
    assert_eq!(
        world.order("sendgift", chair).await,
        told(0, "chair for user-1")
    );
    one.until(NEW).await;
    one.until(OUT_OF_DATE).await;
    let card = |tables: &mut Tables| {
        let all = has(tables, 1);
        let last = all.iter().rfind(|(article, _)| *article == 6).unwrap();
        Gift::read(&last.1)
    };
    let gift = world.change(card);
    assert_eq!(gift.message, "for you");
    assert!(gift.is_trusted && !gift.is_signed);
    assert_eq!(gift.contents.map(|within| within.len()), Some(1));

    let money = json!({"user_id": 1, "currency": "points:5", "amount": 20});
    assert_eq!(
        world.order("sendgift", money).await,
        told(0, "20 ActivityPoints_5 for user-1")
    );
    let gift = world.change(card);
    assert_eq!((gift.money, gift.contents), (Some((5, 20)), Some(vec![])));
}

#[tokio::test]
async fn nobody_gets_more_companions_than_they_have_room_for() {
    let mut house = World::house();
    house.pets.per_person = 1;
    house.bots.per_person = 1;
    let world = World::open(house, |tables| {
        hotel(tables);
        tables.pets.clear();
        tables.bots.clear();
    })
    .await;
    let mut one = world.log_in(1).await;
    let give = |key: &'static str, user: i32| {
        let data = json!({"user_id": user, "type": if key == "givepet" { "0" } else { "generic" }, "figure": "hd-1"});
        world.order(key, data)
    };
    let full = [told(1, "pet inventory full"), told(1, "bot inventory full")];
    let [pets, bots] = full;
    assert_eq!(give("givepet", 1).await, told(0, ""));
    one.until(PET).await;
    one.until(NEW).await;
    assert_eq!(give("givepet", 1).await, pets);
    assert_eq!(give("givebot", 1).await, told(0, ""));
    one.until(BOT).await;
    one.until(NEW).await;
    assert_eq!(give("givebot", 1).await, bots);
    for (key, full) in [("givepet", pets), ("givebot", bots)] {
        assert_eq!(give(key, 2).await, told(0, "offline"));
        assert_eq!(give(key, 2).await, full);
    }
    let stranger = json!({"user_id": 1, "type": 44});
    let unknown = told(1, "pet type not found");
    assert_eq!(world.order("givepet", stranger).await, unknown);
}

#[tokio::test]
async fn a_collectible_is_told_of_until_there_are_no_more() {
    let house = House {
        collectibles: CollectorCare {
            is_on: true,
            ..CollectorCare::default()
        },
        ..World::house()
    };
    let world = World::open(house, hotel).await;
    let mut one = world.log_in(1).await;
    let give = |user: i32, code: &str| {
        let data = json!({"user_id": user, "product_code": code});
        world.order("givecollectible", data)
    };
    assert_eq!(give(1, "chair").await, told(0, ""));
    one.until(COLLECTED).await;
    assert_eq!(number(&one.until(STANDING).await), 5);
    assert_eq!(give(1, "table").await, told(1, "unknown collectible"));
    assert_eq!(give(2, "chair").await, told(0, "offline"));
    let gone = told(1, "collectible sold out");
    assert_eq!(give(2, "chair").await, gone);

    let without = World::with(hotel).await;
    let chair = json!({"user_id": 1, "product_code": "chair"});
    let off = told(1, "collectibles are disabled");
    assert_eq!(without.order("givecollectible", chair).await, off);
}
