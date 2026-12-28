//! Rooms and places in a guild that a website has given to people.

use polaris_protocol::PacketReader;
use polaris_server::bundle::{Sale, Sold};
use polaris_server::guild::Tie;
use polaris_server::purse::Currency;
use polaris_server::shop::{Assortment, StoredPage};
use serde_json::json;

use crate::guilds::{info, tie, with_guild};
use crate::memory::Tables;
use crate::people::rooms;
use crate::world::World;

const MAY_CREATE: u16 = 378;
const BUBBLE: u16 = 1992;
const INFO: u16 = 1702;
const RIGHTS: u16 = 780;

/// Rooms 1 and 2, and pages that sell room 2, a room there is not, and no room.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = [1, 2, 3, 6, 8].map(|user| (user, 1)).into();
    let page = |id, layout: &str, room| StoredPage {
        id,
        parent: -1,
        layout: layout.to_owned(),
        room,
        min_rank: 1,
        is_visible: true,
        is_enabled: true,
        ..StoredPage::default()
    };
    tables.assortment = Assortment {
        pages: vec![
            page(4, "room_bundle", 2),
            page(5, "room_bundle", 99),
            page(6, "default_3x3", 2),
        ],
        ..Assortment::default()
    };
}

fn told(status: u8, message: &str) -> (u8, String) {
    (status, message.to_owned())
}

#[tokio::test]
async fn a_room_from_the_shop_costs_nothing() {
    let world = World::with(|tables| {
        hotel(tables);
        tables.sold = Some(Sold::Done {
            room: 77,
            name: "Like it".to_owned(),
            paid: Vec::new(),
            badges: Vec::new(),
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    let give = |user: i32, page: i32| {
        let data = json!({"user_id": user, "catalog_page": page});
        world.order("sendroombundle", data)
    };
    assert_eq!(give(1, 4).await, told(0, ""));
    let bubble = one.until(BUBBLE).await;
    let bubble = PacketReader::new(&bubble).read_string().unwrap();
    assert_eq!(bubble, "purchasing.room");
    let sale = world.change(|tables| tables.sales.pop());
    let free = Sale {
        user: 1,
        name: "user-1".to_owned(),
        room: 2,
        most: 50,
        credits: 0,
        points: 0,
        currency: Currency::CREDITS,
        is_spared_credits: true,
        is_spared_points: true,
        has_bots: false,
        badges: Vec::new(),
    };
    assert_eq!(sale, Some(free));
    assert_eq!(give(2, 4).await, told(0, "offline"));
    assert_eq!(give(1, 6).await, told(1, "not a room bundle page"));
    assert_eq!(give(1, 7).await, told(1, "not a room bundle page"));
    let none = told(1, "room bundle could not be given");
    assert_eq!(give(1, 5).await, none);
    world.change(|tables| tables.sold = Some(Sold::TooMany(50)));
    let many = told(1, "room bundle could not be given (room limit?)");
    assert_eq!(give(1, 4).await, many);
    one.until(MAY_CREATE).await;
}

#[tokio::test]
async fn a_website_hears_the_number_of_a_room_it_gives() {
    let mut house = World::house();
    house.estate.rooms = 2;
    let world = World::open(house, hotel).await;
    let mut one = world.log_in(1).await;
    let give = |user: i32, room: i32| {
        let data = json!({"user_id": user, "room_id": room});
        world.order("giveroom", data)
    };
    assert_eq!(give(1, 2).await, told(0, "3"));
    assert_eq!(give(1, 2).await, told(1, "room limit reached"));
    one.until(MAY_CREATE).await;
    assert_eq!(give(3, 1).await, told(0, "offline:4"));
    assert_eq!(give(3, 9).await, told(3, "room not found"));
    assert_eq!(give(100, 1).await, told(2, "user not found"));
    let owner = world.change(|tables| tables.rooms[&3].owner_id);
    assert_eq!(owner, 1);
}

#[tokio::test]
async fn somebody_is_in_a_guild_at_once() {
    let world = World::with(|tables| {
        with_guild(tables);
        tables.ranks_of = [1, 2, 3, 6, 8].map(|user| (user, 1)).into();
        tie(tables, 8, Tie::Blocked);
        tie(tables, 6, Tie::Asking);
    })
    .await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    two.so_far().await;
    let give = |user: i32, runs_it: bool| {
        let data = json!({"user_id": user, "group_id": 3, "admin": runs_it});
        world.order("givegroupmembership", data)
    };
    assert_eq!(give(2, false).await, told(0, ""));
    let (guild, _, is_in, _) = info(&two.until(INFO).await);
    assert_eq!((guild, is_in), (3, 1));
    let already = told(1, "already a member");
    assert_eq!(give(2, false).await, already);
    assert_eq!(give(2, true).await, told(0, ""));
    two.until(INFO).await;
    two.until(RIGHTS).await;
    for (user, answer) in [
        (1, already.clone()),
        (2, already),
        (6, told(0, "offline")),
        (8, told(1, "user is blocked from this group")),
        (100, told(2, "user not found")),
    ] {
        assert_eq!(give(user, true).await, answer, "{user}");
    }
    let none = json!({"user_id": 2, "group_id": 4});
    let answer = world.order("givegroupmembership", none).await;
    assert_eq!(answer, told(1, "group not found"));
    let ties = world.change(|tables| [2, 6].map(|user| tables.ties[&(3, user)].0));
    assert_eq!(ties, [Tie::Admin, Tie::Admin]);
}
