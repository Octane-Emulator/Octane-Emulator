//! Looking around in the shop.

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::furniture::Article;
use polaris_server::sample;
use polaris_server::shop::{Assortment, ShopCare, StoredEdition, StoredOffer, StoredPage};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const PAGE: u16 = 804;
const INDEX: u16 = 1032;
const RENEWED: u16 = 1866;
const GIFTS: u16 = 2234;
const DISCOUNT: u16 = 2347;
const FOUND: u16 = 3388;
const PRODUCTS: u16 = 10081;
const RUNTIME: u16 = 10082;

fn page(id: i32, name: &str) -> StoredPage {
    StoredPage {
        id,
        parent: -1,
        name: name.to_owned(),
        caption: name.to_uppercase(),
        layout: "default_3x3".to_owned(),
        min_rank: 1,
        is_visible: true,
        is_enabled: true,
        ..StoredPage::default()
    }
}

fn offer(id: i32, on: i32) -> StoredOffer {
    StoredOffer {
        id,
        contents: "1".to_owned(),
        page: on,
        name: format!("offer {id}"),
        credits: 3,
        amount: 1,
        is_cheaper_by_the_dozen: true,
        finds: -1,
        ..StoredOffer::default()
    }
}

/// Chairs, something for staff, something for the club, what is new, a shut page, and what somebody
/// had before. Of offer 12 one is left, and of 13 none.
fn shop(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![sample::article(1)];
    let limited = |id| StoredOffer {
        edition: 2,
        ..offer(id, 1)
    };
    let edition = |left: &[i32]| StoredEdition {
        total: 2,
        left: left.to_vec(),
    };
    tables.assortment = Assortment {
        pages: vec![
            page(1, "chairs"),
            StoredPage {
                min_rank: 5,
                ..page(2, "staff")
            },
            StoredPage {
                is_for_the_club: true,
                ..page(3, "club")
            },
            page(4, "new_additions"),
            StoredPage {
                is_enabled: false,
                ..page(5, "shut")
            },
            StoredPage {
                layout: "recent_purchases".to_owned(),
                ..page(6, "recent")
            },
            page(7, "gone"),
        ],
        offers: vec![
            offer(11, 1),
            limited(12),
            limited(13),
            offer(21, 2),
            offer(31, 3),
            offer(41, 4),
        ],
        editions: [(12, edition(&[2])), (13, edition(&[]))].into(),
        ..Assortment::default()
    };
}

async fn index(client: &mut Client, shop: &str) -> (Vec<i32>, bool) {
    client
        .say(1195, |body| body.write_string(shop).unwrap())
        .await;
    let body = client.until(INDEX).await;
    let mut body = PacketReader::new(&body);
    body.read_bool().unwrap();
    for _ in 0..3 {
        body.read_i32().unwrap();
    }
    for _ in 0..2 {
        body.read_string().unwrap();
    }
    body.read_i32().unwrap();
    let mut pages = Vec::new();
    for _ in 0..body.read_i32().unwrap() {
        body.read_bool().unwrap();
        body.read_i32().unwrap();
        pages.push(body.read_i32().unwrap());
        body.read_i32().unwrap();
        for _ in 0..2 {
            body.read_string().unwrap();
        }
        for _ in 0..body.read_i32().unwrap() {
            body.read_i32().unwrap();
        }
        assert_eq!(body.read_i32().unwrap(), 0);
    }
    (pages, body.read_bool().unwrap())
}

async fn open(client: &mut Client, page: i32) {
    client
        .say(412, |body| {
            body.write_i32(page);
            body.write_i32(-1);
            body.write_string("NORMAL").unwrap();
        })
        .await;
}

/// The numbers and names of what is on the page somebody is told of.
async fn on_page(client: &mut Client) -> (i32, Vec<i32>) {
    let body = client.until(PAGE).await;
    let mut body = PacketReader::new(&body);
    let page = body.read_i32().unwrap();
    for _ in 0..2 {
        body.read_string().unwrap();
    }
    for _ in 0..2 {
        for _ in 0..body.read_i32().unwrap() {
            body.read_string().unwrap();
        }
    }
    let mut offers = Vec::new();
    for _ in 0..body.read_i32().unwrap() {
        offers.push(read_offer(&mut body));
    }
    (page, offers)
}

/// Reads an offer of one piece of furniture, and says which it is.
fn read_offer(body: &mut PacketReader<'_>) -> i32 {
    let offer = body.read_i32().unwrap();
    body.read_string().unwrap();
    body.read_bool().unwrap();
    for _ in 0..3 {
        body.read_i32().unwrap();
    }
    body.read_bool().unwrap();
    assert_eq!(body.read_i32().unwrap(), 1);
    body.read_string().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap();
    body.read_i32().unwrap();
    if body.read_bool().unwrap() {
        body.read_i32().unwrap();
        body.read_i32().unwrap();
    }
    body.read_i32().unwrap();
    for _ in 0..2 {
        body.read_bool().unwrap();
    }
    for _ in 0..2 {
        body.read_string().unwrap();
    }
    body.read_bool().unwrap();
    offer
}

#[tokio::test]
async fn somebody_sees_the_pages_that_are_for_them() {
    let world = World::with(|tables| {
        shop(tables);
        with(tables, 2, |two| {
            two.rank.id = 7;
            two.club.until = now() + 1000;
            grant(two, "acc_catalog_ids");
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    // The page that is shut is there without its number.
    assert_eq!(index(&mut one, "NORMAL").await.0, [1, 4, -1, 6, 7]);
    let mut two = world.log_in(2).await;
    assert_eq!(index(&mut two, "NORMAL").await.0, [1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(index(&mut two, "BUILDERS_CLUB").await, (vec![], false));
}

#[tokio::test]
async fn a_page_opens_for_whom_it_is() {
    let world = World::with(|tables| {
        shop(tables);
        with(tables, 2, |two| grant(two, "acc_catalog_ids"));
    })
    .await;
    let mut one = world.log_in(1).await;
    // Nothing comes of those that are for others, shut or not there.
    for page in [2, 5, 99, -1] {
        open(&mut one, page).await;
    }
    open(&mut one, 1).await;
    assert_eq!(on_page(&mut one).await, (1, vec![11, 12, 13]));
    // What is for the club can be looked at by whoever knows where it is.
    open(&mut one, 3).await;
    assert_eq!(on_page(&mut one).await, (3, vec![31]));

    let mut two = world.log_in(2).await;
    open(&mut two, 5).await;
    assert_eq!(on_page(&mut two).await, (5, vec![]));
}

#[tokio::test]
async fn what_is_sold_out_goes_to_a_page_of_its_own() {
    let house = House {
        shop: ShopCare {
            sold_out_page: 7,
            ..ShopCare::default()
        },
        ..World::house()
    };
    let world = World::open(house, shop).await;
    let mut one = world.log_in(1).await;
    open(&mut one, 1).await;
    assert_eq!(on_page(&mut one).await, (1, vec![11, 12]));
    open(&mut one, 7).await;
    assert_eq!(on_page(&mut one).await, (7, vec![13]));
}

#[tokio::test]
async fn somebody_is_told_of_what_is_new_until_they_have_seen_it() {
    let world = World::with(shop).await;
    let mut one = world.log_in(1).await;
    assert!(index(&mut one, "NORMAL").await.1);
    one.say(2150, |_| {}).await;
    assert!(!index(&mut one, "NORMAL").await.1);
    assert_eq!(world.change(|tables| tables.newest_seen[&1]), 41);
}

#[tokio::test]
async fn what_somebody_had_before_is_on_a_page() {
    let world = World::with(|tables| {
        shop(tables);
        let pet = sample::article(2);
        let mut definition = (*pet.definition).clone();
        "a0 pet0".clone_into(&mut definition.name);
        tables.catalogue.push(Article {
            definition: definition.into(),
            ..pet
        });
        tables.assortment.offers.push(StoredOffer {
            contents: "2".to_owned(),
            ..offer(51, 1)
        });
        tables.bought.insert(1, vec![31, 51, 999, 11]);
    })
    .await;
    let mut one = world.log_in(1).await;
    open(&mut one, 6).await;
    // Neither a pet nor what is not sold any more.
    assert_eq!(on_page(&mut one).await, (6, vec![31, 11]));
}

#[tokio::test]
async fn an_offer_is_found_by_its_number() {
    let world = World::with(shop).await;
    let mut one = world.log_in(1).await;
    // The first two are for others, and there is no third.
    for number in [21, 31, 99, 12, 11] {
        one.say(2594, |body| body.write_i32(number)).await;
    }
    for number in [12, 11] {
        let body = one.until(FOUND).await;
        assert_eq!(read_offer(&mut PacketReader::new(&body)), number);
    }
}

#[tokio::test]
async fn a_client_is_told_how_the_shop_is_set() {
    let world = World::with(shop).await;
    let mut one = world.log_in(1).await;
    one.say(223, |_| {}).await;
    assert_eq!(number(&one.until(DISCOUNT).await), 100);
    one.say(418, |_| {}).await;
    one.until(GIFTS).await;

    one.say(10082, |body| {
        body.write_i32(1);
        body.write_string(" a\u{7}sk ").unwrap();
    })
    .await;
    let body = one.until(RUNTIME).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 1);
    assert_eq!(body.read_string().unwrap(), "ask");
    assert_eq!(body.read_i32().unwrap(), 8);

    // A page that is not for them has nothing on it.
    for (page, count) in [(2, 0), (1, 3)] {
        tokio::time::sleep(std::time::Duration::from_millis(260)).await;
        one.say(10081, |body| {
            body.write_i32(1);
            body.write_string("ask").unwrap();
            body.write_i32(page);
            body.write_string("NORMAL").unwrap();
        })
        .await;
        let body = one.until(PRODUCTS).await;
        let mut body = PacketReader::new(&body);
        body.read_i32().unwrap();
        body.read_string().unwrap();
        assert_eq!(body.read_i32().unwrap(), page);
        assert_eq!(body.read_i32().unwrap(), count);
    }
}

#[tokio::test]
async fn the_shop_is_read_again_but_not_over_and_over() {
    let world = World::with(|tables| {
        shop(tables);
        with(tables, 1, |one| grant(one, "cmd_update_catalogue"));
    })
    .await;
    let [mut one, mut two] = together(&world).await;
    world.change(|tables| tables.assortment.offers.push(offer(14, 1)));
    talk(&mut one, ":update_catalogue").await;
    two.until(RENEWED).await;
    two.until(DISCOUNT).await;
    two.until(GIFTS).await;
    told(&mut one, "Catalogue has been refreshed!").await;
    open(&mut two, 1).await;
    assert_eq!(on_page(&mut two).await, (1, vec![11, 12, 13, 14]));

    talk(&mut one, ":update_shop").await;
    told(
        &mut one,
        "The catalog was just updated, please wait a few seconds before running this again.",
    )
    .await;
}
