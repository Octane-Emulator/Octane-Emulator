//! Going to rooms and being in them.

use std::time::Duration;

use polaris_server::room::{Access, RoomRecord, Standing};
use polaris_server::sample;

use crate::memory::Tables;
use crate::world::{Client, World, number};

const FRONT: u16 = 122;

/// The doorbell is off, begin, the floor plan, what is outside, rights, likes, no event.
const AT_THE_DOOR: [u16; 7] = [3783, 758, 2031, 2454, 780, 482, 1840];
/// Heights, floor, people, where they are, which room, how thick, all about it, what is on the walls
/// and what is on the floor.
const INSIDE: [u16; 9] = [2753, 1301, 374, 1640, 749, 3547, 687, 1369, 1778];

/// Room 1 belongs to user 1.
fn one_room(change: impl FnOnce(&mut RoomRecord)) -> impl FnOnce(&mut Tables) {
    move |tables| {
        let mut room = sample::room(1);
        change(&mut room);
        tables.rooms.insert(1, room);
    }
}

async fn ask(client: &mut Client, room: i32, password: &str) -> Vec<u16> {
    client.ask_for_room(room, password).await;
    let mut heard = client.hear(1).await;
    // Whatever comes with it comes at once.
    heard.extend(client.so_far().await);
    heard
}

#[tokio::test]
async fn going_to_a_room_takes_asking_and_then_entering() {
    let world = World::with(one_room(|_| {})).await;
    let mut client = world.log_in(7).await;
    client.ask_for_room(1, "").await;
    assert_eq!(client.hear(7).await, AT_THE_DOOR);

    client.say(2300, |_| {}).await;
    assert_eq!(client.hear(INSIDE.len()).await, INSIDE);
}

#[tokio::test]
async fn an_owner_is_told_that_the_room_is_theirs() {
    let world = World::with(one_room(|_| {})).await;
    let mut client = world.log_in(1).await;
    client.ask_for_room(1, "").await;
    client.until(339).await;
    assert_eq!(number(&client.until(780).await), 5);
}

#[tokio::test]
async fn people_see_each_other_come_walk_and_go() {
    let world = World::with(one_room(|_| {})).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut two = world.log_in(2).await;
    two.go_to(1).await;
    assert_eq!(number(&one.until(374).await), 1, "one more has come");

    two.walk(3, 3).await;
    for _ in 0..2 {
        let step = one.until(1640).await;
        let step = String::from_utf8_lossy(&step);
        if step.contains("/mv ") {
            two.say(105, |_| {}).await;
            assert_eq!(
                one.until(2661).await,
                b"\0\x011",
                "the second to come has gone"
            );
            return;
        }
    }
    panic!("nobody saw them walk");
}

#[tokio::test]
async fn whoever_walks_out_of_the_door_may_come_straight_back() {
    let world = World::with(one_room(|_| {})).await;
    let mut client = world.log_in(7).await;
    client.go_to(1).await;
    client.walk(1, 1).await;
    client.until(1640).await;
    client.until(1640).await;
    client.walk(0, 1).await;
    client.until(FRONT).await;

    client.go_to(1).await;
}

#[tokio::test]
async fn a_room_that_is_not_there_leads_to_the_front() {
    let world = World::with(|_| {}).await;
    let mut client = world.log_in(7).await;
    assert_eq!(ask(&mut client, 404, "").await, [FRONT]);
    client.say(2300, |_| {}).await;
    assert_eq!(client.so_far().await, [0; 0], "there is nothing to enter");
}

#[tokio::test]
async fn a_floor_that_cannot_be_read_leads_to_the_front() {
    let world = World::with(one_room(|room| room.model.squares = String::new())).await;
    let mut client = world.log_in(7).await;
    client.ask_for_room(1, "").await;
    client.until(1840).await;
    client.say(2300, |_| {}).await;
    assert_eq!(client.hear(1).await, [FRONT]);
}

#[tokio::test]
async fn whoever_is_turned_away_is_told_as_much_as_they_may_know() {
    let world = World::with(|tables| {
        for (id, access) in [
            (1, Access::Password),
            (2, Access::Doorbell),
            (3, Access::Invisible),
            (4, Access::Friends),
            (5, Access::Open),
        ] {
            let mut room = sample::room(id);
            room.access = access;
            room.password = "sesame".to_owned();
            tables.rooms.insert(id, room);
        }
        tables.standings.insert(
            (5, 7),
            Standing {
                is_banned: true,
                ..Standing::default()
            },
        );
    })
    .await;
    let mut client = world.log_in(7).await;
    assert_eq!(ask(&mut client, 1, "guess").await, [1600, FRONT]);
    assert_eq!(ask(&mut client, 2, "").await, [878, FRONT]);
    assert_eq!(ask(&mut client, 3, "").await, [FRONT]);
    assert_eq!(ask(&mut client, 4, "").await, [899, FRONT]);
    assert_eq!(ask(&mut client, 5, "").await, [899, FRONT]);
    assert_eq!(ask(&mut client, 1, "sesame").await, AT_THE_DOOR);
}

#[tokio::test]
async fn a_room_is_full_when_as_many_are_in_as_fit() {
    let world = World::with(one_room(|room| room.max_users = 1)).await;
    let mut first = world.log_in(7).await;
    first.go_to(1).await;
    let mut second = world.log_in(8).await;
    assert_eq!(ask(&mut second, 1, "").await, [899, FRONT]);

    first.say(105, |_| {}).await;
    first.so_far().await;
    // The room says so by itself, a moment later.
    for _ in 0..50 {
        tokio::time::sleep(Duration::from_millis(25)).await;
        world.change(|tables| tables.rooms.insert(2, sample::room(2)));
        ask(&mut second, 2, "").await;
        if ask(&mut second, 1, "").await == AT_THE_DOOR {
            return;
        }
    }
    panic!("there is room again, and nobody gets in");
}

#[tokio::test]
async fn somebody_ends_up_in_the_room_they_asked_for_last() {
    let world = World::with(|tables| {
        tables.rooms.insert(1, sample::room(1));
        tables.rooms.insert(2, sample::room(2));
        tables.slow.insert(1, Duration::from_millis(200));
    })
    .await;
    let mut client = world.log_in(7).await;
    client.ask_for_room(1, "").await;
    client.ask_for_room(2, "").await;
    assert_eq!(client.hear(7).await, AT_THE_DOOR);
    client.say(2300, |_| {}).await;
    assert_eq!(number(&client.until(749).await), 2);
}

#[tokio::test]
async fn whoever_goes_back_to_the_front_is_not_taken_to_the_room_after_all() {
    let world = World::with(one_room(|_| {})).await;
    world.change(|tables| tables.slow.insert(1, Duration::from_millis(100)));
    let mut client = world.log_in(7).await;
    client.ask_for_room(1, "").await;
    client.say(105, |_| {}).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(client.so_far().await, [0; 0]);
}

#[tokio::test]
async fn going_to_another_room_leaves_the_one_before() {
    let world = World::with(|tables| {
        tables.rooms.insert(1, sample::room(1));
        tables.rooms.insert(2, sample::room(2));
    })
    .await;
    let mut resident = world.log_in(1).await;
    resident.go_to(1).await;
    let mut client = world.log_in(7).await;
    client.go_to(1).await;
    resident.until(374).await;

    client.go_to(2).await;
    resident.until(2661).await;
}

#[tokio::test]
async fn a_client_that_stutters_is_taken_there_once() {
    let world = World::with(one_room(|_| {})).await;
    let mut client = world.log_in(7).await;
    for _ in 0..3 {
        client.ask_for_room(1, "").await;
    }
    assert_eq!(client.hear(7).await, AT_THE_DOOR);
    client.say(2300, |_| {}).await;
    client.say(2300, |_| {}).await;
    assert_eq!(client.hear(INSIDE.len()).await, INSIDE);
    assert_eq!(client.so_far().await, [0; 0]);
}

/// The next to come in finds it as it is in the database by then.
#[tokio::test]
async fn a_room_everybody_has_left_is_opened_afresh() {
    let world = World::with(one_room(|_| {})).await;
    let mut client = world.log_in(7).await;
    client.go_to(1).await;
    client.walk(1, 1).await;
    client.until(1640).await;
    client.until(1640).await;
    client.walk(0, 1).await;
    client.until(FRONT).await;

    world.change(|tables| {
        let room = tables.rooms.get_mut(&1).unwrap();
        room.model.squares = "xxx\r000\rx00".to_owned();
    });
    client.ask_for_room(1, "").await;
    client.until(1840).await;
    client.say(2300, |_| {}).await;
    assert_eq!(number(&client.until(2753).await), 3, "squares across");
}

#[tokio::test]
async fn a_client_may_ask_about_a_room_without_going_there() {
    let world = World::with(one_room(|_| {})).await;
    let mut client = world.log_in(7).await;
    client
        .say(2230, |body| {
            body.write_i32(1);
            body.write_i32(0);
            body.write_i32(1);
        })
        .await;
    let about = client.until(687).await;
    assert_eq!(about[0], 0, "it is not going there");
    assert_eq!(number(&about[1..]), 1);
}
