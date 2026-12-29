//! Looking for treasure, over a connection.

use polaris_protocol::PacketReader;
use polaris_server::purse::Currency;
use polaris_server::sample;
use polaris_server::treasure::{Hunt, Hunts};

use crate::memory::Tables;
use crate::people::{rooms, with};
use crate::world::{Client, World, number};

const FIRST_WINNER: u16 = 9485;
const TOO_LOW: u16 = 2383;
const TRAIL: u16 = 3368;
const NEW_BADGE: u16 = 2493;
const NEW_THINGS: u16 = 2103;

/// Two pieces are hidden in room 1, and one in room 2.
fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.catalogue = vec![sample::article(1), sample::article(4)];
    for (id, room) in [(5, 1), (6, 1), (7, 2)] {
        let mut item = sample::stored(id, 9);
        item.place.room = room;
        (item.place.x, item.place.y) = (id, 3);
        tables.furniture.insert(id, item);
    }
    let hunt = |id, code: &str, level| Hunt {
        id,
        code: code.to_owned(),
        level,
        level_in_club: 0,
        badge: "EGG".to_owned(),
        furniture: 4,
        pay: (Currency::DUCKETS, 0),
    };
    tables.treasure.hunts = Hunts {
        hunts: vec![hunt(1, "eggs", 0), hunt(2, "gold", 900)],
        hidden: vec![(1, 5), (1, 6), (2, 7)],
        won: Vec::new(),
    };
    for user in [1, 2] {
        with(tables, user, |account| account.achievement_score = 10);
    }
}

async fn click(client: &mut Client, item: i32) {
    client
        .say(6002, |body| {
            body.write_i32(item);
            body.write_i32(0);
        })
        .await;
}

async fn trail(client: &mut Client) -> (String, i32, i32, bool) {
    let packet = client.until(TRAIL).await;
    let mut body = PacketReader::new(&packet);
    let code = body.read_string().unwrap().into_owned();
    let [found, pieces] = [(); 2].map(|()| body.read_i32().unwrap());
    (code, found, pieces, body.read_bool().unwrap())
}

#[tokio::test]
async fn whoever_finds_it_all_gets_something_and_the_first_is_known_to_all() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    one.go_to(1).await;

    click(&mut one, 7).await;
    click(&mut one, 5).await;
    let told = trail(&mut one).await;
    assert_eq!(told, ("eggs".to_owned(), 1, 2, false), "7 is not here");
    click(&mut one, 5).await;
    assert_eq!(trail(&mut one).await.1, 1, "it is found once");
    click(&mut one, 6).await;
    assert_eq!(trail(&mut one).await, ("eggs".to_owned(), 2, 2, true));
    let badge = one.until(NEW_BADGE).await;
    assert!(badge.windows(13).any(|part| part == b"Treasure Hunt"));
    one.until(NEW_THINGS).await;
    for client in [&mut one, &mut two] {
        let packet = client.until(FIRST_WINNER).await;
        let mut body = PacketReader::new(&packet);
        assert_eq!(body.read_string().unwrap(), "eggs");
        assert_eq!(body.read_i32().unwrap(), 1);
    }

    two.go_to(1).await;
    for item in [5, 6] {
        click(&mut two, item).await;
        trail(&mut two).await;
    }
    two.until(NEW_BADGE).await;
    assert!(!one.so_far().await.contains(&FIRST_WINNER));
}

#[tokio::test]
async fn whoever_has_not_done_enough_finds_nothing() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    one.go_to(2).await;
    click(&mut one, 7).await;
    let told = one.until(TOO_LOW).await;
    assert_eq!(number(&told[6..10]), 900);
    assert!(world.change(|tables| tables.treasure.found.is_empty()));
}

#[tokio::test]
async fn a_hotel_can_do_without() {
    let mut house = World::house();
    house.hides_treasure = false;
    let world = World::open(house, hotel).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    click(&mut one, 5).await;
    assert!(!one.so_far().await.contains(&TRAIL));
}
