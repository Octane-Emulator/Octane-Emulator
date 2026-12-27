//! The shop, from the tables to what is told of it.

use std::fmt::Write;
use std::time::{SystemTime, UNIX_EPOCH};

use polaris_persistence::{Database, DatabaseConfig};
use polaris_protocol::Packet;
use polaris_server::chat::Bubbles;
use polaris_server::furniture::Catalogue;
use polaris_server::house::{House, Settings};
use polaris_server::shop::packet::{self, Counter, Shopper};
use polaris_server::shop::{Mode, Offer, Shop, ShopCare};
use polaris_server::store::{MySqlStore, Store};

use crate::fixture::Fixture;

/// A shop with one of everything that is odd.
const SHOP: &str = include_str!("shop.sql");

fn hotel_with_a_shop() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(SHOP);
    Some(hotel)
}

/// A shop, and what goes with it.
struct Hotel {
    catalogue: Catalogue,
    care: ShopCare,
    bubbles: Bubbles,
    shop: Shop,
}

impl Hotel {
    fn new(store: &MySqlStore) -> Self {
        let catalogue: Catalogue = store.catalogue().unwrap().into_iter().collect();
        let care = House::new(&Settings::new(store.settings().unwrap())).shop;
        let shop = Shop::new(store.assortment().unwrap(), &catalogue, &care);
        Self {
            catalogue,
            care,
            bubbles: Bubbles::new(store.bubbles().unwrap(), Vec::new()),
            shop,
        }
    }

    fn counter(&self) -> Counter<'_> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        Counter {
            shop: &self.shop,
            catalogue: &self.catalogue,
            care: &self.care,
            bubbles: &self.bubbles,
            now: i64::try_from(now.as_secs()).unwrap(),
        }
    }

    fn answer(&self, what: &str) -> String {
        let words: Vec<&str> = what.split(' ').collect();
        let number = |text: &str| text.parse::<i32>().unwrap();
        let packet = match *words.as_slice() {
            ["index", who, mode] => {
                let shopper = Shopper {
                    rank: if who == "2" { 7 } else { 1 },
                    is_in_club: who != "0",
                    sees_numbers: who == "2",
                };
                packet::index(&self.shop, shopper, mode, who == "1")
            }
            ["rank", mode, page] => {
                let page = self.shop.page(Mode::of(mode).wing(), number(page)).unwrap();
                return page.record.min_rank.to_string();
            }
            ["page", mode, page] => {
                let wing = Mode::of(mode).wing();
                let recent: Vec<&Offer> = [1, 5, 2]
                    .into_iter()
                    .filter_map(|offer| self.shop.offer(wing, offer))
                    .collect();
                let first = number(page) * 3;
                let page = self.shop.page(wing, number(page)).unwrap();
                packet::opened(self.counter(), page, &recent, (first, mode))
            }
            ["products", mode, page] => {
                let wing = Mode::of(mode).wing();
                let shown = self.shop.page(wing, number(page)).unwrap();
                packet::products(self.counter(), "req", number(page), Some((wing, shown)))
            }
            ["found", offer] => {
                let offer = self.shop.find(number(offer), 1, false).unwrap();
                packet::found(self.counter(), offer)
            }
            ["discount"] => packet::discount(&self.care),
            ["gifts"] => packet::gifts(&self.shop, &self.care),
            ["renewed"] => packet::renewed(),
            ["runtime", version] => packet::runtime(&self.care, "req", version == "1"),
            _ => panic!("nobody is told of {what}"),
        };
        hex(&packet.unwrap())
    }

    /// Holds it to what the emulator says of the same tables, and gives back how much that was.
    fn compare(&self, golden: &str) -> usize {
        let lines = golden.lines().filter(|line| !line.starts_with('#'));
        lines
            .map(|line| {
                let (what, expected) = line.split_once('\t').unwrap();
                assert_eq!(self.answer(what), expected, "{what}");
            })
            .count()
    }
}

fn hex(packet: &Packet) -> String {
    let mut hex = String::new();
    for byte in packet.frame() {
        write!(hex, "{byte:02x}").unwrap();
    }
    hex
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn a_shop_is_told_of_the_same() {
    let Some(hotel) = hotel_with_a_shop() else {
        return;
    };
    let path = std::env::var("POLARIS_SHOP_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/shop.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    assert_eq!(Hotel::new(&hotel.store).compare(&golden), 89);
}

/// Everything the emulator says of the shop in `POLARIS_SHOP_DB`, on the server the other tests use,
/// has to be in the file that `POLARIS_SHOP_GOLDEN` names.
#[test]
#[ignore = "it takes a hotel's database, and what the emulator says of it"]
fn a_whole_shop_is_told_of_the_same() {
    let var = |name| std::env::var(name).unwrap();
    let database = Database::connect(&DatabaseConfig {
        host: var("POLARIS_TEST_DB_HOST"),
        user: "root".to_owned(),
        password: var("POLARIS_TEST_DB_PASSWORD"),
        database: var("POLARIS_SHOP_DB"),
        ..DatabaseConfig::default()
    })
    .unwrap();
    let hotel = Hotel::new(&MySqlStore::new(database));
    let golden = std::fs::read_to_string(var("POLARIS_SHOP_GOLDEN")).unwrap();
    assert!(hotel.compare(&golden) > 0);
}

#[test]
fn an_edition_has_as_many_numbers_as_it_says() {
    let Some(hotel) = hotel_with_a_shop() else {
        return;
    };
    let shop = Hotel::new(&hotel.store).shop;
    let numbers = "SELECT GROUP_CONCAT(o SEPARATOR ' ') FROM (SELECT CONCAT(catalog_item_id, ':', \
         GROUP_CONCAT(number ORDER BY number SEPARATOR '')) AS o FROM catalog_items_limited \
         GROUP BY catalog_item_id ORDER BY catalog_item_id) AS numbers";
    // 22 had two of its five and 23 none of its four. 35 has been more than it is now.
    let written = "20:123 21:12 22:12345 23:1234 35:12";
    assert_eq!(hotel.ask(numbers), written);
    let left = [20, 21, 22, 23, 35].map(|offer| shop.left_of(offer));
    assert_eq!(left, [2, 0, 4, 4, 2]);

    // Reading it again makes no more of them.
    drop(hotel.store.assortment().unwrap());
    assert_eq!(hotel.ask(numbers), written);
}

#[test]
fn what_somebody_bought_last_comes_first() {
    let Some(hotel) = hotel_with_a_shop() else {
        return;
    };
    assert_eq!(hotel.store.bought_by(1).unwrap(), [1, 5, 999, 14, 2]);
    assert_eq!(hotel.store.bought_by(3).unwrap(), [0; 0]);
}

#[test]
fn what_somebody_has_seen_is_never_older() {
    let Some(hotel) = hotel_with_a_shop() else {
        return;
    };
    assert_eq!(hotel.store.newest_seen(1).unwrap(), 0);
    for offer in [30, 40, 35] {
        hotel.store.see_newest(1, offer).unwrap();
    }
    assert_eq!(hotel.store.newest_seen(1).unwrap(), 40);
}
