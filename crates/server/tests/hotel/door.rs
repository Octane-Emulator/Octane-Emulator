//! Ringing the bell of a room, and waiting in line while it is full.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::room::{Access, RoomRecord};
use polaris_server::sample;

use crate::memory::Tables;
use crate::world::{Client, World, number};

const FRONT: u16 = 122;
const FORWARD: u16 = 160;
const OPENED: u16 = 758;
const DENIED: u16 = 878;
const REFUSED: u16 = 899;
const IN_LINE: u16 = 2208;
const RINGS: u16 = 2309;
const NO_LONGER_WATCHES: u16 = 3242;
const BELL_DONE: u16 = 3783;

/// Room 1 of user 1, and room 2 of user 2, of which the first is like this.
fn rooms(change: impl FnOnce(&mut RoomRecord)) -> impl FnOnce(&mut Tables) {
    |tables| {
        let mut room = sample::room(1);
        change(&mut room);
        tables.rooms.insert(1, room);
        let mut room = sample::room(2);
        (room.owner_id, room.owner_name) = (2, "user-2".to_owned());
        tables.rooms.insert(2, room);
    }
}

fn with_bell(room: &mut RoomRecord) {
    room.access = Access::Doorbell;
}

async fn answer(client: &mut Client, name: &str, opens: bool) {
    client
        .say(1644, |body| {
            body.write_string(name).unwrap();
            body.write_bool(opens);
        })
        .await;
}

async fn switch(client: &mut Client, aim: i32) {
    client.say(3093, |body| body.write_i32(aim)).await;
}

async fn front(client: &mut Client) {
    client.say(105, |_| {}).await;
}

/// Who rings.
async fn ring(client: &mut Client) -> String {
    let body = client.until(RINGS).await;
    PacketReader::new(&body).read_string().unwrap().into_owned()
}

/// Which room, and whose ringing is over.
async fn done(client: &mut Client) -> (i32, String) {
    let body = client.until(BELL_DONE).await;
    let mut body = PacketReader::new(&body);
    let room = body.read_i32().unwrap();
    (room, body.read_string().unwrap().into_owned())
}

/// What somebody waits for, and how many are before them.
async fn place_in_line(client: &mut Client) -> (i32, i32) {
    let body = client.until(IN_LINE).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 1);
    body.read_i32().unwrap();
    body.read_string().unwrap();
    let aim = body.read_i32().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap();
    (aim, body.read_i32().unwrap())
}

async fn inside(world: &World, user: i32) -> Client {
    let mut client = world.log_in(user).await;
    client.go_to(1).await;
    client.so_far().await;
    client
}

#[tokio::test]
async fn whoever_rings_comes_in_once_somebody_opens() {
    let world = World::with(rooms(with_bell)).await;
    let mut owner = inside(&world, 1).await;
    let mut guest = world.log_in(7).await;
    guest.ask_for_room(1, "").await;
    assert_eq!(ring(&mut owner).await, "user-7");
    assert_eq!(ring(&mut guest).await, "");
    // Nobody is let in who has not rung.
    answer(&mut owner, "user-8", true).await;
    assert_eq!(owner.so_far().await, [0; 0]);

    answer(&mut owner, "USER-7", true).await;
    for _ in 0..2 {
        assert_eq!(done(&mut owner).await, (1, "user-7".to_owned()));
        assert_eq!(done(&mut guest).await, (1, String::new()));
    }
    guest.until(1840).await;
    guest.say(2300, |_| {}).await;
    guest.until(687).await;

    // Somebody without rights hears nothing of others, and lets nobody in.
    owner.so_far().await;
    let mut other = world.log_in(8).await;
    other.ask_for_room(1, "").await;
    ring(&mut owner).await;
    assert!(!guest.so_far().await.contains(&RINGS));
    answer(&mut guest, "user-8", true).await;
    guest.so_far().await;
    assert_eq!(other.so_far().await, [RINGS]);
    answer(&mut owner, "user-8", false).await;
    assert_eq!(number(&other.until(DENIED).await), 1);
    other.until(FRONT).await;
    // That was the answer.
    answer(&mut owner, "user-8", true).await;
    owner.so_far().await;
    assert_eq!(other.so_far().await, [0; 0]);
}

#[tokio::test]
async fn a_bell_nobody_can_hear_is_not_answered() {
    let world = World::with(|tables| {
        rooms(with_bell)(tables);
        tables.standing(1, 8).has_rights = true;
    })
    .await;
    let mut guest = world.log_in(7).await;
    guest.ask_for_room(1, "").await;
    assert_eq!(guest.so_far().await, [DENIED, FRONT]);

    // Whoever could have let them in goes, and somebody else stays.
    let mut owner = inside(&world, 1).await;
    let mut other = inside(&world, 8).await;
    guest.ask_for_room(1, "").await;
    ring(&mut owner).await;
    ring(&mut other).await;
    front(&mut owner).await;
    owner.so_far().await;
    assert_eq!(guest.so_far().await, [RINGS]);
    front(&mut other).await;
    assert_eq!(number(&guest.until(DENIED).await), 1);
}

#[tokio::test]
async fn whoever_goes_away_does_not_ring_any_more() {
    let world = World::with(rooms(with_bell)).await;
    let mut owner = inside(&world, 1).await;
    let mut guest = world.log_in(7).await;
    guest.ask_for_room(1, "").await;
    guest.until(RINGS).await;
    front(&mut guest).await;
    guest.until(FRONT).await;
    assert_eq!(done(&mut owner).await, (1, "user-7".to_owned()));

    guest.ask_for_room(1, "").await;
    guest.until(RINGS).await;
    guest.go_to(2).await;
    assert_eq!(done(&mut owner).await, (1, "user-7".to_owned()));
    answer(&mut owner, "user-7", true).await;
    owner.so_far().await;
    assert!(!guest.so_far().await.contains(&BELL_DONE));

    let mut other = world.log_in(8).await;
    other.ask_for_room(1, "").await;
    other.until(RINGS).await;
    drop(other);
    assert_eq!(done(&mut owner).await, (1, "user-8".to_owned()));
}

#[tokio::test]
async fn a_full_room_is_waited_for_in_line() {
    let world = World::with(rooms(|room| room.max_users = 1)).await;
    let mut first = inside(&world, 7).await;
    let mut second = world.log_in(8).await;
    second.ask_for_room(1, "").await;
    assert_eq!(second.so_far().await, [BELL_DONE, IN_LINE, FRONT]);
    let mut third = world.log_in(9).await;
    third.ask_for_room(1, "").await;
    assert_eq!(place_in_line(&mut third).await, (2, 1));
    assert_eq!(place_in_line(&mut second).await, (2, 0));

    // They are counted by what they wait for.
    switch(&mut second, 3).await;
    switch(&mut second, 1).await;
    assert_eq!(place_in_line(&mut second).await, (1, 0));
    assert_eq!(place_in_line(&mut third).await, (2, 0));

    front(&mut first).await;
    assert_eq!(number(&second.until(NO_LONGER_WATCHES).await), 1);
    assert_eq!(number(&second.until(FORWARD).await), 1);
    assert_eq!(place_in_line(&mut third).await, (2, 0));
    // Their place is theirs, whoever comes by meanwhile.
    let mut fourth = world.log_in(10).await;
    fourth.ask_for_room(1, "").await;
    assert_eq!(place_in_line(&mut fourth).await, (2, 1));
    second.go_to(1).await;

    // Whoever has had enough is not waited for.
    front(&mut third).await;
    third.until(FRONT).await;
    assert_eq!(place_in_line(&mut fourth).await, (2, 0));
    front(&mut second).await;
    fourth.until(FORWARD).await;
    fourth.go_to(1).await;
    assert!(!third.so_far().await.contains(&FORWARD));
}

#[tokio::test]
async fn the_owner_and_those_with_rights_need_no_place() {
    let world = World::with(|tables| {
        rooms(|room| room.max_users = 1)(tables);
        tables.standing(1, 8).has_rights = true;
    })
    .await;
    let _guest = inside(&world, 7).await;
    inside(&world, 8).await;
    inside(&world, 1).await;
}

#[tokio::test]
async fn of_two_at_the_door_the_first_to_go_in_has_the_place() {
    let world = World::with(rooms(|room| room.max_users = 1)).await;
    let mut one = world.log_in(7).await;
    let mut two = world.log_in(8).await;
    for client in [&mut one, &mut two] {
        client.ask_for_room(1, "").await;
        client.until(1840).await;
    }
    two.say(2300, |_| {}).await;
    two.until(687).await;
    one.say(2300, |_| {}).await;
    assert_eq!(place_in_line(&mut one).await, (2, 0));
    one.until(FRONT).await;
}

#[tokio::test]
async fn a_place_nobody_comes_for_goes_to_the_next() {
    let house = House {
        holds_places_for: Duration::from_millis(300),
        ..World::house()
    };
    let world = World::open(house, rooms(|room| room.max_users = 1)).await;
    let mut first = inside(&world, 7).await;
    let mut second = world.log_in(8).await;
    second.ask_for_room(1, "").await;
    second.until(FRONT).await;
    let mut third = world.log_in(9).await;
    third.ask_for_room(1, "").await;
    third.until(FRONT).await;
    front(&mut first).await;
    second.until(FORWARD).await;
    // The room has closed behind the last one meanwhile.
    third.until(FORWARD).await;
    third.go_to(1).await;
    second.ask_for_room(1, "").await;
    second.until(IN_LINE).await;
}

#[tokio::test]
async fn whoever_waits_gets_in_when_more_fit_in() {
    let world = World::with(|tables| {
        rooms(|room| room.max_users = 1)(tables);
        let mut owner = sample::account(1);
        let permissions = &mut owner.rank.permissions;
        permissions.insert(
            "cmd_setmax".to_owned(),
            polaris_server::account::Grant::Held,
        );
        tables.tickets.insert("a-ticket-for-1".to_owned(), owner);
    })
    .await;
    let mut owner = inside(&world, 1).await;
    let mut guest = world.log_in(7).await;
    guest.ask_for_room(1, "").await;
    guest.until(FRONT).await;
    crate::people::talk(&mut owner, ":setmax 1").await;
    owner.so_far().await;
    assert!(!guest.so_far().await.contains(&FORWARD));
    crate::people::talk(&mut owner, ":setmax 2").await;
    guest.until(FORWARD).await;
    guest.go_to(1).await;
}

#[tokio::test]
async fn whoever_is_let_in_waits_for_a_place_like_everybody_else() {
    let world = World::with(rooms(|room| {
        room.max_users = 1;
        with_bell(room);
    }))
    .await;
    let mut owner = inside(&world, 1).await;
    let mut guest = world.log_in(7).await;
    guest.ask_for_room(1, "").await;
    guest.until(RINGS).await;
    answer(&mut owner, "user-7", true).await;
    let told = [guest.until(IN_LINE).await, guest.until(FRONT).await];
    assert_eq!(told[1], [0; 0]);
    // There is no way back out of that line.
    front(&mut guest).await;
    assert_eq!(guest.so_far().await, [0; 0]);
    front(&mut owner).await;
    guest.until(FORWARD).await;
    // The bell is as it was.
    guest.ask_for_room(1, "").await;
    assert_eq!(number(&guest.until(DENIED).await), 1);
}

#[tokio::test]
async fn a_ban_is_not_waited_out_at_the_door() {
    let world = World::with(|tables| {
        rooms(|room| room.max_users = 1)(tables);
        tables.standing(1, 7).is_banned = true;
    })
    .await;
    let _owner = inside(&world, 1).await;
    let mut guest = world.log_in(7).await;
    guest.ask_for_room(1, "").await;
    let told = guest.so_far().await;
    assert_eq!(told, [REFUSED, FRONT]);
    assert!(!told.contains(&OPENED));
}
