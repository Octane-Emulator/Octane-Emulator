//! The badges people have, and those they wear.

use polaris_protocol::PacketReader;

use crate::people::*;
use crate::world::{Client, World};

const ALL: u16 = 717;
const WORN: u16 = 1087;

/// Reads who wears what: the user, and each badge with where it is worn, how many have it and how rare it is.
fn worn(body: &[u8]) -> (i32, Vec<(i32, String, i32, i32)>) {
    let mut body = PacketReader::new(body);
    let user = body.read_i32().unwrap();
    let count = body.read_i32().unwrap();
    let badge = |body: &mut PacketReader<'_>| {
        let slot = body.read_i32().unwrap();
        let code = body.read_string().unwrap().into_owned();
        (
            slot,
            code,
            body.read_i32().unwrap(),
            body.read_i32().unwrap(),
        )
    };
    let badges = (0..count).map(|_| badge(&mut body)).collect();
    assert!(body.is_empty());
    (user, badges)
}

async fn wear(client: &mut Client, wanted: [(i32, &str); 5]) {
    tokio::time::sleep(std::time::Duration::from_millis(260)).await;
    client
        .say(644, |body| {
            for (slot, code) in wanted {
                body.write_i32(slot);
                body.write_string(code).unwrap();
            }
        })
        .await;
}

async fn ask_what_is_worn(client: &mut Client, user: i32) -> Vec<(i32, String, i32, i32)> {
    client.say(2091, |body| body.write_i32(user)).await;
    let (whose, badges) = worn(&client.until(WORN).await);
    assert_eq!(whose, user);
    badges
}

#[tokio::test]
async fn whoever_is_in_the_room_sees_which_badges_somebody_puts_on() {
    let world = World::with(|tables| {
        rooms(tables);
        for (user, code) in [(1, "ADM"), (1, "ACH_1"), (2, "ADM"), (3, "ADM")] {
            tables.badge(user, code);
        }
        tables.pinned.insert(3, 1);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut other = world.log_in(2).await;
    one.go_to(1).await;
    other.go_to(1).await;

    let badge = |slot, code: &str, owners, tier| (slot, code.to_owned(), owners, tier);
    wear(
        &mut one,
        [(1, "ach_1"), (2, "ADM"), (3, "ADM"), (4, ""), (5, "NONE")],
    )
    .await;
    let put_on = [badge(1, "ACH_1", 1, 6), badge(2, "ADM", 3, 5)];
    for client in [&mut one, &mut other] {
        assert_eq!(worn(&client.until(WORN).await), (1, put_on.to_vec()));
    }
    world
        .wait_for(|tables| tables.pinned.get(&1) == Some(&2) && tables.pinned.get(&2) == Some(&1))
        .await;

    // A place there is not is none at all.
    wear(&mut one, [(1, ""), (2, ""), (3, ""), (4, ""), (6, "")]).await;
    assert_eq!(ask_what_is_worn(&mut other, 1).await, put_on);
    // Of somebody who is not there it is known too.
    assert_eq!(ask_what_is_worn(&mut one, 2).await, [badge(1, "ADM", 3, 5)]);
    assert_eq!(ask_what_is_worn(&mut one, 9).await, []);

    wear(&mut one, [(1, ""), (2, ""), (3, ""), (4, ""), (5, "ADM")]).await;
    let (_, left) = worn(&other.until(WORN).await);
    assert_eq!(left, [badge(5, "ADM", 3, 5)]);
}

#[tokio::test]
async fn somebody_is_shown_every_badge_they_have() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.badge(1, "ADM");
        tables.badge(1, "ACH_1");
        tables.pinned.insert(2, 3);
    })
    .await;
    let mut one = world.let_in(1).await;
    one.say(2769, |_| {}).await;
    let body = one.until(ALL).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), 2);
    for (id, code) in [(1, "ADM"), (2, "ACH_1")] {
        assert_eq!(body.read_i32().unwrap(), id);
        assert_eq!(body.read_string().unwrap(), code);
        assert_eq!(
            [body.read_i32().unwrap(), body.read_i32().unwrap()],
            [1, 6],
            "nobody else has it"
        );
    }
    assert_eq!([body.read_i32().unwrap(), body.read_i32().unwrap()], [1, 3]);
    assert_eq!(body.read_string().unwrap(), "ACH_1");
    assert!(body.is_empty());
}
