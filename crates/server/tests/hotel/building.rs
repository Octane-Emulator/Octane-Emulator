//! Building with a height of one's own, over a connection.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::{grant, with};
use crate::world::{Client, World, number};

const MAY_BUILD: u16 = 9350;
const PUT_DOWN: u16 = 1534;
const LEVEL: u16 = 2816;

/// Room 1 belongs to user 1, who has chair 5 with them and a tile, 6, in it.
fn site(tables: &mut Tables) {
    let mut room = sample::room(1);
    (room.owner_id, room.owner_name) = (1, "user-1".to_owned());
    tables.rooms.insert(1, room);
    let mut tile = sample::article(2);
    let definition = Arc::make_mut(&mut tile.definition);
    definition.kind = Kind::named("stack_helper");
    tables.catalogue = vec![sample::article(1), tile];
    tables.furniture.insert(5, sample::stored(5, 1));
    let mut tile = sample::stored(6, 1);
    tile.article = 2;
    (tile.place.room, tile.place.x, tile.place.y) = (1, 2, 2);
    tables.furniture.insert(6, tile);
    for user in [1, 2] {
        with(tables, user, |account| grant(account, "cmd_buildheight"));
    }
}

/// Whether somebody may build as high as they like, and from where to where.
async fn may_build(client: &mut Client) -> (bool, i32, i32) {
    let body = client.until(MAY_BUILD).await;
    let mut body = PacketReader::new(&body);
    let may = body.read_bool().unwrap();
    (may, body.read_i32().unwrap(), body.read_i32().unwrap())
}

async fn pick(client: &mut Client, height: i32) {
    client
        .say(9351, |body| {
            body.write_bool(true);
            body.write_i32(height);
        })
        .await;
}

#[tokio::test]
async fn an_owner_puts_a_chair_in_the_air() {
    let mut house = World::house();
    house.building = (0, 20);
    let world = World::open(house, site).await;
    let mut one = world.log_in(1).await;
    one.ask_for_room(1, "").await;
    assert_eq!(may_build(&mut one).await, (true, 0, 20));
    one.go_to(1).await;
    // It goes no higher than the hotel has it.
    pick(&mut one, 9_999).await;
    one.say(1258, |body| body.write_string("5 1 1 0").unwrap())
        .await;
    one.until(PUT_DOWN).await;
    let chair = world.stored(5, 1).await;
    assert!((chair.place.z - 20.0).abs() < 1e-9, "{}", chair.place.z);

    // Once they build as usual again it is put exactly where they say.
    tokio::time::sleep(Duration::from_millis(150)).await;
    one.say(9351, |body| {
        body.write_bool(false);
        body.write_i32(0);
    })
    .await;
    one.say(10019, |body| {
        for number in [5, 2, 1, 12_500, 2] {
            body.write_i32(number);
        }
    })
    .await;
    world
        .wait_for(|tables| {
            let place = &tables.furniture[&5].place;
            (place.x, place.y, place.rotation) == (2, 1, 2) && (place.z - 1.25).abs() < 1e-9
        })
        .await;
}

#[tokio::test]
async fn a_tile_is_set_to_a_height() {
    let world = World::with(site).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    one.say(3839, |body| {
        body.write_i32(6);
        body.write_i32(150);
    })
    .await;
    let body = one.until(LEVEL).await;
    assert_eq!(number(&body), 6);
    assert_eq!(number(&body[4..]), 150);
    one.say(2687, |body| {
        body.write_i32(6);
        body.write_bool(true);
    })
    .await;
    let body = one.until(LEVEL).await;
    assert!(number(&body[4..]) < 150);
}

#[tokio::test]
async fn a_visitor_may_not_until_they_have_rights() {
    let world = World::with(site).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.ask_for_room(1, "").await;
    assert_eq!(may_build(&mut two).await, (false, 0, 80));
    two.go_to(1).await;
    one.say(808, |body| body.write_i32(2)).await;
    assert_eq!(may_build(&mut two).await, (true, 0, 80));
}
