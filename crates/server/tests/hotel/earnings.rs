//! The window in which people collect what they have earned, over a connection.

use std::collections::HashMap;
use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::house::{House, Settings};
use polaris_server::market::MarketCare;
use polaris_server::purse::{Currency, Purse};
use polaris_server::sample;
use serde_json::json;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const WINDOW: u16 = 9407;
const CLAIMED: u16 = 9408;
const NEWS: u16 = 1753;
const NEW_BADGE: u16 = 2493;
const CREDITS: u16 = 3475;
const NEW_THINGS: u16 = 2103;
const BOUGHT: u16 = 2032;

fn house(settings: &[(&str, &str)]) -> House {
    let settings = settings.iter().map(|&(name, value)| {
        let name = format!("earnings.{name}");
        (name, value.to_owned())
    });
    let mut settings: HashMap<String, String> = settings.collect();
    settings.insert("earnings.enabled".to_owned(), "1".to_owned());
    let mut house = World::house();
    house.earnings = House::new(&Settings::new(settings)).earnings;
    house.market = MarketCare {
        is_open: true,
        ..MarketCare::default()
    };
    house
}

fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![sample::article(4)];
    for id in [10, 11] {
        let mut item = sample::stored(id, 1);
        item.article = 4;
        tables.furniture.insert(id, item);
    }
    for user in [1, 2] {
        tables.money.insert((user, -1), 500);
        with(tables, user, |account| {
            account.may_trade = true;
            account.purse = Purse::new([(Currency::CREDITS, 500)]);
        });
    }
}

/// The rows that can be collected now.
fn open_rows(packet: &[u8]) -> Vec<String> {
    let mut body = PacketReader::new(packet);
    let count = body.read_i32().unwrap();
    let mut open = Vec::new();
    for _ in 0..count {
        let name = body.read_string().unwrap().into_owned();
        let is_on = body.read_bool().unwrap();
        if body.read_bool().unwrap() && is_on {
            open.push(name);
        }
        body.read_i32().unwrap();
        for _ in 0..body.read_i32().unwrap() {
            body.read_string().unwrap();
            body.read_i32().unwrap();
            body.read_i32().unwrap();
            body.read_string().unwrap();
        }
    }
    assert!(body.is_empty());
    open
}

async fn look(client: &mut Client) -> Vec<String> {
    client.say(9308, |_| {}).await;
    open_rows(&client.until(WINDOW).await)
}

async fn collect(client: &mut Client, row: &str) {
    client
        .say(9309, |body| body.write_string(row).unwrap())
        .await;
}

/// What came of the first row that was asked for.
async fn upshot(client: &mut Client) -> (String, String) {
    let packet = client.until(CLAIMED).await;
    let mut body = PacketReader::new(&packet);
    assert!(body.read_i32().unwrap() > 0);
    let row = body.read_string().unwrap().into_owned();
    (row, body.read_string().unwrap().into_owned())
}

async fn pause(milliseconds: u64) {
    tokio::time::sleep(Duration::from_millis(milliseconds)).await;
}

fn is(row: &str, status: &str) -> (String, String) {
    (row.to_owned(), status.to_owned())
}

#[tokio::test]
async fn a_row_is_collected_once_a_day() {
    let house = house(&[
        ("daily_gift.credits", "15"),
        ("daily_gift.badge", "GIFT"),
        ("daily_gift.item_id", "4"),
    ]);
    let world = World::open(house, hotel).await;
    let mut one = world.log_in(1).await;
    assert_eq!(look(&mut one).await, ["daily_gift"]);
    collect(&mut one, "daily_gift").await;
    let told = one.all_before(CLAIMED).await;
    let told: Vec<u16> = told.iter().map(|(header, _)| *header).collect();
    for header in [NEW_BADGE, NEW_THINGS, CREDITS] {
        assert!(told.contains(&header), "{header}: {told:?}");
    }
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 515);
    pause(1100).await;
    collect(&mut one, "daily_gift").await;
    assert_eq!(upshot(&mut one).await, is("daily_gift", "already_claimed"));
    pause(1100).await;
    collect(&mut one, "nothing").await;
    let (_, status) = upshot(&mut one).await;
    assert_eq!(status, "unknown_category");
    assert_eq!(look(&mut one).await, Vec::<String>::new());
}

#[tokio::test]
async fn what_is_owed_waits_in_the_window() {
    let world = World::open(house(&[]), |tables| {
        hotel(tables);
        tables.put_up(7, 10, (1, 100), now());
        tables.owed.push((1, 30, "credits".to_owned()));
        tables.earnings.wired.push((1, "games", 4));
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    assert_eq!(look(&mut one).await, ["games", "hc_payday"]);
    two.say(1603, |body| body.write_i32(7)).await;
    two.until(BOUGHT).await;
    // The seller hears that there is something in the third row.
    let news = one.until(NEWS).await;
    assert_eq!(news, [3]);
    pause(600).await;
    assert_eq!(look(&mut one).await, ["games", "marketplace", "hc_payday"]);
    one.say(9310, |_| {}).await;
    one.until(CLAIMED).await;
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 634);
    pause(600).await;
    assert_eq!(look(&mut one).await, Vec::<String>::new());
}

#[tokio::test]
async fn every_step_of_the_score_is_worth_something() {
    let house = house(&[
        ("achievements.credits", "10"),
        ("achievements.score.step", "100"),
    ]);
    let world = World::open(house, hotel).await;
    let mut one = world.log_in(1).await;
    assert_eq!(look(&mut one).await, Vec::<String>::new());
    let score = |amount: i32| {
        let data = json!({"user_id": 1, "amount": amount});
        world.order("giveachievementscore", data)
    };
    assert_eq!(score(250).await.0, 0);
    assert_eq!(one.until(NEWS).await, [2]);
    pause(600).await;
    assert_eq!(look(&mut one).await, ["achievements"]);
    collect(&mut one, "achievements").await;
    assert_eq!(upshot(&mut one).await, is("achievements", "success"));
    // The step from nothing counts as well, so there are three.
    assert_eq!(world.change(|tables| tables.money[&(1, -1)]), 530);
}
