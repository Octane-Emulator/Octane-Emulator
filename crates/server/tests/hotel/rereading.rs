//! What the hotel reads again while people are in it, because staff or a website have it do so.

use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::account::Ranks;
use octane_server::sample;
use octane_server::shop::Assortment;
use octane_server::soundboard::{Pressers, Sound};
use octane_server::wheel::WheelCare;
use serde_json::json;

use crate::memory::Tables;
use crate::people::{grant, line, rooms, talk, together, told, with};
use crate::world::World;

const HEIGHTS: u16 = 2753;
const DISCOUNT: u16 = 2347;
const RENEWED: u16 = 1866;
const PADS: u16 = 9405;
const WHEEL: u16 = 9401;

fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![sample::article(2)];
    with(tables, 1, |account| {
        grant(account, "cmd_update_items");
        grant(account, "cmd_update_config");
    });
}

fn answer(status: u8, message: &str) -> (u8, String) {
    (status, message.to_owned())
}

#[tokio::test]
async fn rooms_hear_how_high_everything_is_once_furniture_has_changed() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    world.change(|tables| tables.catalogue.push(sample::article(3)));
    talk(&mut one, ":update_items").await;
    two.until(HEIGHTS).await;
    told(&mut one, "Items have been refreshed!").await;
    assert_eq!(world.order("updateitems", json!({})).await, answer(0, ""));
    two.until(HEIGHTS).await;
    let given = json!({"user_id": 2, "itemid": 3});
    assert_eq!(world.order("givefurni", given).await, answer(0, ""));
}

#[tokio::test]
async fn the_hotel_is_set_differently_at_once() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    world.change(|tables| tables.rules.chat.max_length = 5);
    talk(&mut one, ":update_config").await;
    told(&mut one, "Configuration reloaded!").await;
    talk(&mut two, "a long story").await;
    assert_eq!(line(&mut one, 1446).await.0, "a lon");
}

#[tokio::test]
async fn the_next_payday_is_when_the_settings_say_from_then_on() {
    let world = World::with(hotel).await;
    let [mut one, _two] = together(&world).await;
    world.change(|tables| {
        let payday = &mut tables.rules.payday;
        payday.is_held = true;
        payday.next = Some(crate::people::now() + 90 * 60 + 30);
    });
    talk(&mut one, ":update_config").await;
    told(&mut one, "Configuration reloaded!").await;
    one.say(869, |_| {}).await;
    let centre = one.until(3277).await;
    // How many minutes it is until then.
    assert_eq!(centre[centre.len() - 4..], [0, 0, 0, 90]);
}

#[tokio::test]
async fn a_website_has_what_it_has_changed_read() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.rooms.get_mut(&1).unwrap().soundboard = Pressers::Everybody;
        let rank = sample::account(1).rank;
        tables.ranks = Ranks::new([rank], std::collections::HashMap::new());
    })
    .await;
    let [mut one, _two] = together(&world).await;
    one.so_far().await;
    let nothing = || json!({});
    world.change(|tables| {
        tables.sounds = vec![Sound {
            id: 5,
            name: "Pad".to_owned(),
            is_on: true,
            ..Sound::default()
        }];
        tables.rules = House {
            wheel: WheelCare {
                costs: 77,
                ..tables.rules.wheel
            },
            ..House::default()
        };
        tables.assortment = Assortment::default();
    });
    for key in [
        "updatewordfilter",
        "updatewheel",
        "updatesoundboard",
        "updatecatalog",
        "updatecatalog",
    ] {
        assert_eq!(world.order(key, nothing()).await, answer(0, ""), "{key}");
    }
    let pads = one.until(PADS).await;
    assert!(pads.windows(3).any(|part| part == b"Pad"));
    one.until(RENEWED).await;
    one.say(9301, |_| {}).await;
    let wheel = one.until(WHEEL).await;
    let mut wheel = PacketReader::new(&wheel);
    let told: Vec<i32> = (0..4).map(|_| wheel.read_i32().unwrap()).collect();
    assert!(told.contains(&77), "{told:?}");
}

#[tokio::test]
async fn a_website_names_what_is_to_be_read() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    one.so_far().await;
    let read = |what: &str| world.order("reloadcontent", json!({"target": what}));
    for what in [
        "achievements",
        "bots",
        "calendar",
        "Chat_Bubbles",
        "config",
        "daily-tasks",
        "guildparts",
        "items",
        "navigator",
        "permissions",
        "petdata",
        "polls",
        "quests",
        "rewardtracks",
        "texts",
        " WordFilter ",
        "youtube",
        "catalog",
    ] {
        assert_eq!(read(what).await, answer(0, ""), "{what}");
    }
    let again = "The catalog was reloaded less than 5 seconds ago; try again shortly.";
    assert_eq!(read("catalog").await, answer(1, again));
    assert_eq!(read("discounts").await, answer(0, ""));
    one.until(DISCOUNT).await;
    let (status, names) = read("walls").await;
    assert_eq!(status, 1);
    assert!(names.starts_with("Unknown target. Use one of: achievements, bots,"));
    assert_eq!(read(" ").await, answer(1, "target is required"));
    let log = world.change(|tables| tables.watch_book.clone());
    let written = |name: &str| {
        let line = format!("All-in-1 Manager hotel.reload.{name}: target={name} ip=rcon");
        log.iter().filter(|&entry| *entry == line).count()
    };
    assert_eq!(written("chatbubbles"), 1);
    assert_eq!(written("catalog"), 1);
    assert_eq!(written("calendar"), 1);
}
