//! The picnic show in a room, over a connection.

use octane_protocol::PacketReader;

use crate::people::{rooms, together, with};
use crate::world::{Client, World};

const ON: u16 = 10331;
const PLAY: u16 = 10332;
const PAUSE: std::time::Duration = std::time::Duration::from_millis(1050);

async fn play(client: &mut Client, what: &str) {
    client
        .say(PLAY, |body| body.write_string(what).unwrap())
        .await;
}

/// In which room, what is on, and since when.
async fn on(client: &mut Client) -> (i32, String, i32) {
    let told = client.until(ON).await;
    let mut body = PacketReader::new(&told);
    (
        body.read_i32().unwrap(),
        body.read_string().unwrap().into_owned(),
        body.read_i32().unwrap(),
    )
}

#[tokio::test]
async fn everybody_sees_the_show_of_the_owner() {
    let world = World::with(rooms).await;
    let [mut owner, mut guest] = together(&world).await;
    // Not a guest's to say: the first that anybody hears of is the owner's.
    play(&mut guest, "paris").await;
    play(&mut owner, "New York").await;
    for client in [&mut owner, &mut guest] {
        assert_eq!(on(client).await, (1, "new york".to_owned(), 0));
    }

    tokio::time::sleep(PAUSE).await;
    let mut late = world.log_in(3).await;
    late.go_to(1).await;
    let (room, what, gone_by) = on(&mut late).await;
    assert_eq!((room, what.as_str()), (1, "new york"));
    assert!((1000..60_000).contains(&gone_by), "{gone_by}");

    play(&mut owner, "stop").await;
    for client in [&mut guest, &mut late] {
        assert_eq!(on(client).await, (1, "stop".to_owned(), 0));
    }
}

#[tokio::test]
async fn staff_play_it_in_any_room_and_those_with_rights_do_not() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.standing(1, 2).has_rights = true;
        with(tables, 3, |account| account.rank.level = 4);
        with(tables, 4, |account| account.rank.level = 3);
    })
    .await;
    let [mut owner, mut helper] = together(&world).await;
    let mut staff = world.log_in(3).await;
    staff.go_to(1).await;
    let mut other = world.log_in(4).await;
    other.go_to(1).await;
    play(&mut helper, "rome").await;
    play(&mut other, "tokyo").await;
    tokio::time::sleep(PAUSE).await;
    play(&mut staff, "").await;
    assert_eq!(on(&mut owner).await, (1, String::new(), 0));
}
