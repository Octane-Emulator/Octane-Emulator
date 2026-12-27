//! Spaces in rooms that people rent to build in.

use std::sync::Arc;

use polaris_game::furniture::Kind;
use polaris_protocol::PacketReader;
use polaris_server::purse::{Currency, Purse};
use polaris_server::sample;

use crate::memory::Tables;
use crate::people::with;
use crate::world::{Client, World, number};

const ABOUT: u16 = 3559;
const LET: u16 = 2046;
const NOT_LET: u16 = 1868;
const CREDITS: u16 = 3475;

const A_WEEK: i32 = 7 * 86_400;

/// Room 1 of user 1 has a space in it that costs 60 credits. User 2 has 100, and is in the club.
fn space(tables: &mut Tables) {
    let mut room = sample::room(1);
    room.owner_id = 1;
    tables.rooms.insert(1, room);
    let mut article = sample::article(1);
    let definition = Arc::make_mut(&mut article.definition);
    definition.kind = Kind::named("rentable_space");
    "hblooza_spacerent3x2".clone_into(&mut definition.name);
    tables.catalogue = vec![article];
    let mut item = sample::stored(5, 1);
    (item.place.room, item.place.x, item.place.y) = (1, 2, 1);
    "0:0".clone_into(&mut item.state);
    tables.furniture.insert(5, item);
    tables.money.insert((2, -1), 100);
    with(tables, 2, |account| {
        account.purse = Purse::new([(Currency::CREDITS, 100)]);
        account.club.until = i64::from(i32::MAX);
    });
}

async fn ask(client: &mut Client, header: u16) {
    client.say(header, |body| body.write_i32(5)).await;
}

/// Whether it is rented, why somebody may not have it, by whom, what they are called and what it costs.
async fn about(client: &mut Client) -> (bool, i32, i32, String, i32) {
    ask(client, 872).await;
    let body = client.until(ABOUT).await;
    let mut body = PacketReader::new(&body);
    let is_let = body.read_bool().unwrap();
    let (why, who) = (body.read_i32().unwrap(), body.read_i32().unwrap());
    let name = body.read_string().unwrap().into_owned();
    body.read_i32().unwrap();
    (is_let, why, who, name, body.read_i32().unwrap())
}

#[tokio::test]
async fn somebody_rents_a_space_for_a_week() {
    let world = World::with(space).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    assert_eq!(about(&mut one).await, (false, 203, 0, "Unknown".into(), 60));
    ask(&mut one, 2946).await;
    assert_eq!(number(&one.until(NOT_LET).await), 203);

    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    assert_eq!(about(&mut two).await.1, 0);
    ask(&mut two, 2946).await;
    two.until(CREDITS).await;
    let left = number(&two.until(LET).await);
    assert!((A_WEEK - 5..=A_WEEK).contains(&left), "{left}");
    assert_eq!(world.change(|tables| tables.money[&(2, -1)]), 40);
    let taken = (true, 100, 2, "user-2".to_owned(), 60);
    assert_eq!(about(&mut one).await, taken);

    ask(&mut one, 1667).await;
    one.until(ABOUT).await;
    assert!(!about(&mut one).await.0);
    let is_left = |tables: &Tables| tables.book.contains(&"2 left 5".to_owned());
    world.keeps(is_left, true).await;
}

#[tokio::test]
async fn somebody_who_is_not_here_is_known_by_name_all_the_same() {
    let world = World::with(|tables| {
        space(tables);
        let item = tables.furniture.get_mut(&5).unwrap();
        "7:2147483647".clone_into(&mut item.state);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let seven = (true, 100, 7, "seven".to_owned(), 60);
    assert_eq!(about(&mut one).await, seven);
}
