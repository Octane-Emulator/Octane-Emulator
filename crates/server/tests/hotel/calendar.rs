//! A calendar with a door for each day, over a connection.

use std::time::{SystemTime, UNIX_EPOCH};

use polaris_protocol::PacketReader;
use polaris_server::calendar::{Campaign, FORCES, Reward, STAFF};
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const CALENDAR: u16 = 2531;
const DOOR: u16 = 2551;
const FOLLOW: u16 = 2023;
const BUBBLE: u16 = 1992;
const NEW_BADGE: u16 = 2493;
const CREDITS: u16 = 3475;
const NEW_THINGS: u16 = 2103;

fn since(days: i64) -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    i64::try_from(now.as_secs()).unwrap() - days * 86_400 - 1000
}

/// It is the fifth day of the calendar of the hotel, and another one has just begun.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    tables.catalogue = vec![sample::article(4)];
    tables.money.insert((2, -1), 10);
    let campaign = |id, name: &str, days| Campaign {
        id,
        name: name.to_owned(),
        since: since(days),
        days: 24,
        closes: true,
        rewards: vec![Reward {
            id: 7,
            name: "%credits% credits".to_owned(),
            credits: 15,
            badge: "ADVENT".to_owned(),
            item: 4,
            club: Some("HABBO_CLUB".to_owned()),
            club_days: 3,
            ..Reward::default()
        }],
        ..Campaign::default()
    };
    tables.calendars.campaigns = vec![campaign(1, "xmas", 4), campaign(2, "easter", 0)];
    with(tables, 1, |account| {
        grant(account, STAFF);
        grant(account, FORCES);
        grant(account, "cmd_calendar");
        grant(account, "cmd_update_calendar");
    });
    with(tables, 2, |account| {
        account.rank.permissions.clear();
        grant(account, "cmd_calendar");
    });
}

/// Which it is, what day, and the doors that are opened.
async fn calendar(client: &mut Client) -> (String, i32, Vec<i32>) {
    let packet = client.until(CALENDAR).await;
    let mut body = PacketReader::new(&packet);
    let name = body.read_string().unwrap().into_owned();
    body.read_string().unwrap();
    let day = body.read_i32().unwrap();
    body.read_i32().unwrap();
    let count = body.read_i32().unwrap();
    let doors = (0..count).map(|_| body.read_i32().unwrap()).collect();
    (name, day, doors)
}

/// Whether it is open, and what is written on what is behind it.
async fn door(client: &mut Client) -> (bool, String) {
    let packet = client.until(DOOR).await;
    let mut body = PacketReader::new(&packet);
    let is_open = body.read_bool().unwrap();
    (is_open, body.read_string().unwrap().into_owned())
}

fn first(packet: &[u8]) -> String {
    let mut body = PacketReader::new(packet);
    body.read_string().unwrap().into_owned()
}

async fn open_hotel() -> World {
    let mut house = World::house();
    house.calendar.is_on = true;
    "xmas".clone_into(&mut house.calendar.campaign);
    World::open(house, hotel).await
}

async fn open(client: &mut Client, header: u16, name: &str, day: i32) {
    client
        .say(header, |body| {
            body.write_string(name).unwrap();
            body.write_i32(day);
        })
        .await;
}

#[tokio::test]
async fn whoever_opens_a_door_gets_what_is_behind_it_once() {
    let world = open_hotel().await;
    let mut two = world.log_in(2).await;
    let xmas = || "xmas".to_owned();
    assert_eq!(calendar(&mut two).await, (xmas(), 4, vec![]));
    let packet = two.until(FOLLOW).await;
    let view = first(&packet);
    assert_eq!(view, "openView/calendar");

    open(&mut two, 2257, "xmas", 3).await;
    assert_eq!(door(&mut two).await, (true, "15 credits".to_owned()));
    two.until(NEW_BADGE).await;
    two.until(NEW_THINGS).await;
    let credits = two.until(CREDITS).await;
    let credits = first(&credits);
    assert_eq!(credits, "25.0");
    let mut bubbles = Vec::new();
    while bubbles.len() < 3 {
        let packet = two.until(BUBBLE).await;
        let kind = first(&packet);
        if let Some(kind) = kind.strip_prefix("calendar.reward.") {
            bubbles.push(kind.to_owned());
        }
    }
    assert_eq!(bubbles, ["credits", "club", "furni"]);

    // It is open already; the next is closed for good, and another calendar is not for them.
    for (header, day) in [(2257, 3), (3889, 1)] {
        open(&mut two, header, "xmas", day).await;
        assert_eq!(door(&mut two).await, (false, String::new()));
        assert_eq!(calendar(&mut two).await, (xmas(), 4, vec![3]));
    }
    open(&mut two, 2257, "easter", 0).await;
    assert!(!door(&mut two).await.0);
}

#[tokio::test]
async fn whoever_looks_after_the_calendars_opens_any_of_them() {
    let world = open_hotel().await;
    let [mut one, mut two] = together(&world).await;
    talk(&mut one, ":calendar easter").await;
    let mut shown = calendar(&mut one).await;
    if shown.0 == "xmas" {
        shown = calendar(&mut one).await;
    }
    assert_eq!(shown, ("easter".to_owned(), 0, vec![]));
    open(&mut one, 3889, "xmas", 0).await;
    assert!(door(&mut one).await.0);

    // For whoever does not, what comes behind it does not count.
    talk(&mut two, ":calendar easter").await;
    assert_eq!(calendar(&mut two).await.0, "xmas");

    world.change(|tables| tables.calendars.campaigns.clear());
    talk(&mut one, ":update_calendar").await;
    told(&mut one, "Calendar updated successfully!").await;
    talk(&mut one, ":calendar").await;
    told(&mut one, "That calendar campaign does not exist.").await;
}
