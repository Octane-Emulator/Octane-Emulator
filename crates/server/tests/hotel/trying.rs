//! Trying one's own room out, and picking several things up at once, over a connection.

use octane_protocol::PacketReader;
use octane_server::sample;

use crate::memory::Tables;
use crate::people::{grant, with};
use crate::world::{Client, World, number};

const RIGHTS: u16 = 780;
const MAY_BUILD: u16 = 9350;
const REFUSED: u16 = 1992;

/// Room 1 belongs to user 1, who has box 5 with them, and boxes 6 and 7 in it.
fn site(tables: &mut Tables) {
    let mut room = sample::room(1);
    (room.owner_id, room.owner_name) = (1, "user-1".to_owned());
    tables.rooms.insert(1, room);
    tables.catalogue = vec![sample::article(1)];
    tables.furniture.insert(5, sample::stored(5, 1));
    for id in [6, 7] {
        let mut there = sample::stored(id, 1);
        (there.place.room, there.place.x, there.place.y) = (1, 2, id - 4);
        tables.furniture.insert(id, there);
    }
    with(tables, 1, |account| grant(account, "cmd_buildheight"));
}

/// They have it switched on, or off, that they try rooms out.
async fn try_out(client: &mut Client, is_on: bool) {
    client
        .say(1226, |body| {
            for flag in [true, false, is_on] {
                body.write_bool(flag);
            }
            body.write_i32(0);
            body.write_bool(false);
            body.write_bool(false);
            body.write_string("").unwrap();
        })
        .await;
}

/// What they are told they may do, and whether they may build at a height of their own.
async fn may(client: &mut Client) -> (i32, bool) {
    let rights = number(&client.until(RIGHTS).await);
    let body = client.until(MAY_BUILD).await;
    (rights, PacketReader::new(&body).read_bool().unwrap())
}

async fn put_down(client: &mut Client) {
    client
        .say(1258, |body| body.write_string("5 1 1 0").unwrap())
        .await;
}

#[tokio::test]
async fn an_owner_tries_their_room_out_until_they_have_had_enough() {
    let world = World::with(site).await;
    let mut one = world.log_in(1).await;
    one.ask_for_room(1, "").await;
    let (owner, high) = may(&mut one).await;
    assert!(owner > 0 && high);
    one.go_to(1).await;

    try_out(&mut one, true).await;
    assert_eq!(may(&mut one).await, (0, false));
    put_down(&mut one).await;
    one.until(REFUSED).await;
    assert_eq!(world.stored(5, 0).await.place.room, 0);

    try_out(&mut one, false).await;
    assert_eq!(may(&mut one).await, (owner, true));
    // It was still with them.
    tokio::time::sleep(std::time::Duration::from_millis(600)).await;
    put_down(&mut one).await;
    world
        .wait_for(|tables| tables.furniture[&5].place.room == 1)
        .await;
}

#[tokio::test]
async fn nobody_tries_rooms_out_because_they_did_the_last_time() {
    let world = World::with(|tables| {
        site(tables);
        with(tables, 1, |account| {
            "0,0,1,0,".clone_into(&mut account.preferences.wired_menu);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.ask_for_room(1, "").await;
    let (owner, high) = may(&mut one).await;
    assert!(owner > 0 && high);
    // It holds from room to room for as long as they are here.
    one.go_to(1).await;
    try_out(&mut one, true).await;
    assert_eq!(may(&mut one).await, (0, false));
    one.ask_for_room(2, "").await;
    one.ask_for_room(1, "").await;
    assert_eq!(may(&mut one).await, (0, false));
}

#[tokio::test]
async fn several_things_are_picked_up_at_once() {
    let world = World::with(site).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    // More than may be asked at once is not looked at.
    one.say(10017, |body| {
        for number in [101, 6] {
            body.write_i32(number);
        }
    })
    .await;
    // One that is not there is passed over.
    one.say(10017, |body| {
        for number in [3, 6, 99, 7] {
            body.write_i32(number);
        }
    })
    .await;
    world
        .wait_for(|tables| [6, 7].iter().all(|id| tables.furniture[id].place.room == 0))
        .await;
}
