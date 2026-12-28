//! What people promise to achieve on statues of theirs, over a connection.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::{Engraving, Kind};
use polaris_protocol::PacketReader;
use polaris_server::promise::Promise;
use polaris_server::sample;

use crate::achievements::{achievement, did};
use crate::memory::Tables;
use crate::people::{now, rooms};
use crate::world::{Client, World};

/// The last that somebody is told of a room they come into.
const ROOM: u16 = 687;
const PICK: u16 = 66;
const KEPT: u16 = 740;
const STANDING: u16 = 3370;
const STATUE: i32 = 6;
const A_WEEK: i32 = 7 * 86_400;

/// Room 1 belongs to user 1, who has a statue in it, number 6, and one that is put away, number 7. They have begun two
/// things, and are done with one.
fn statues(tables: &mut Tables) {
    rooms(tables);
    let mut room = sample::room(1);
    (room.owner_id, room.owner_name) = (1, "user-1".to_owned());
    tables.rooms.insert(1, room);
    let mut statue = sample::article(1);
    let definition = Arc::make_mut(&mut statue.definition);
    definition.kind = Kind::named("achievement_resolution");
    "ny_resolution".clone_into(&mut definition.name);
    tables.catalogue = vec![statue];
    for (id, room) in [(STATUE, 1), (7, 0)] {
        let mut statue = sample::stored(id, 1);
        statue.article = 1;
        (statue.place.room, statue.place.x, statue.place.y) = (room, 2, 2);
        "0".clone_into(&mut statue.state);
        tables.furniture.insert(id, statue);
    }
    tables.achieved.achievements = vec![
        achievement(5, "RoomEntry", &[(10, 0), (20, 0)]),
        achievement(3, "Done", &[(1, 0)]),
        achievement(4, "NotBegun", &[(1, 0)]),
        achievement(8, "Motto", &[(2, 0)]),
    ];
    for (name, far) in [("RoomEntry", 12), ("Done", 1), ("Motto", 0)] {
        tables.achieved.progress.insert((1, name.to_owned()), far);
    }
}

fn promise(item: i32, achievement: i32, level: i32, until: i64) -> Promise {
    Promise {
        item,
        user: 1,
        achievement,
        level,
        badge: format!("ACH_Some{level}"),
        since: now() - 86_400,
        until,
        kept_at: 0,
    }
}

async fn inside(world: &World, user: i32) -> Client {
    let mut client = world.log_in(user).await;
    client.go_to(1).await;
    client
}

/// Looks at the statue, which nobody can twice in half a second.
async fn look(client: &mut Client, achievement: i32) {
    tokio::time::sleep(Duration::from_millis(510)).await;
    client
        .say(359, |body| {
            body.write_i32(STATUE);
            body.write_i32(achievement);
        })
        .await;
}

async fn outcome(world: &World, item: i32, outcome: i32) {
    let is_so = |state: &str| Engraving::read(state).outcome == outcome && state != "0";
    world
        .wait_for(|tables| is_so(&tables.furniture[&item].state))
        .await;
}

/// What they may promise: the achievement, their level, the badge, the level to get to and what is against it.
async fn choices(client: &mut Client) -> Vec<(i32, i32, String, i32, i32)> {
    let body = client.until(PICK).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_i32().unwrap(), STATUE);
    let count = body.read_i32().unwrap();
    let mut one = || {
        (
            body.read_i32().unwrap(),
            body.read_i32().unwrap(),
            body.read_string().unwrap().into_owned(),
            body.read_i32().unwrap(),
            body.read_i32().unwrap(),
        )
    };
    let all = (0..count).map(|_| one()).collect();
    assert_eq!(body.read_i32().unwrap(), A_WEEK);
    all
}

async fn told_of_keeping(client: &mut Client) -> [String; 2] {
    both_words(&client.until(KEPT).await)
}

fn both_words(body: &[u8]) -> [String; 2] {
    let mut body = PacketReader::new(body);
    [(); 2].map(|()| body.read_string().unwrap().into_owned())
}

#[tokio::test]
async fn somebody_picks_what_they_promise_and_takes_it_back() {
    let world = World::with(|tables| {
        statues(tables);
        let other = promise(7, 8, 1, now() + 500);
        tables.promises.0.insert(7, other);
    })
    .await;
    let mut one = inside(&world, 1).await;
    look(&mut one, 0).await;
    let all = [
        (3, 1, "ACH_Done1".to_owned(), 1, 1),
        (5, 1, "ACH_RoomEntry2".to_owned(), 2, 0),
        (8, 0, "ACH_Motto1".to_owned(), 1, 2),
    ];
    assert_eq!(choices(&mut one).await, all);

    look(&mut one, 5).await;
    let body = one.until(STANDING).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(
        [body.read_i32().unwrap(), body.read_i32().unwrap()],
        [STATUE, 5]
    );
    assert_eq!(body.read_string().unwrap(), "ACH_RoomEntry2");
    let progress = body.read_i32().unwrap();
    assert!((12..20).contains(&progress), "{progress}");
    assert_eq!(body.read_i32().unwrap(), 20);
    assert!((A_WEEK - 60..=A_WEEK).contains(&body.read_i32().unwrap()));
    outcome(&world, STATUE, Engraving::OPEN).await;

    one.say(3144, |body| body.write_i32(STATUE)).await;
    outcome(&world, STATUE, Engraving::NONE).await;
    world
        .wait_for(|tables| !tables.promises.0.contains_key(&STATUE))
        .await;
}

#[tokio::test]
async fn what_cannot_be_promised_is_not() {
    let world = World::with(statues).await;
    let mut one = inside(&world, 1).await;
    for achievement in [3, 4, 99] {
        look(&mut one, achievement).await;
        assert_eq!(choices(&mut one).await.len(), 3);
    }
    world.wait_for(|tables| tables.promises.0.is_empty()).await;
}

#[tokio::test]
async fn nobody_promises_anything_on_a_statue_of_somebody_else() {
    let world = World::with(statues).await;
    let mut two = inside(&world, 2).await;
    look(&mut two, 5).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    look(&mut one, 0).await;
    choices(&mut one).await;
    world.wait_for(|tables| tables.promises.0.is_empty()).await;
}

#[tokio::test]
async fn a_promise_is_kept_at_the_level_and_its_statues_show_it() {
    let world = World::with(|tables| {
        statues(tables);
        tables
            .achieved
            .progress
            .insert((1, "RoomEntry".to_owned()), 19);
        for item in [STATUE, 7] {
            let mut open = promise(item, 5, 2, now() + 500);
            open.badge = format!("ACH_On{item}");
            tables.promises.0.insert(item, open);
        }
    })
    .await;
    // One statue is in a room that is not open, and the other with them, which is the one they are told of.
    let mut one = world.log_in(1).await;
    one.ask_for_room(2, "").await;
    one.until(1840).await;
    one.say(2300, |_| {}).await;
    // Whether they are told of it before they are of the room or after is nobody's to say.
    let mut told = BTreeMap::new();
    while !(told.contains_key(&ROOM) && told.contains_key(&KEPT)) {
        let (header, body) = one.next().await.unwrap();
        told.insert(header, body);
    }
    assert_eq!(both_words(&told[&KEPT]), ["ny_resolution", "ACH_On7"]);
    outcome(&world, STATUE, Engraving::KEPT).await;
    outcome(&world, 7, Engraving::KEPT).await;

    one.go_to(1).await;
    look(&mut one, 0).await;
    assert_eq!(
        told_of_keeping(&mut one).await,
        ["ny_resolution", "ACH_On6"]
    );
}

#[tokio::test]
async fn a_statue_in_the_room_shows_it_when_its_promise_is_kept() {
    let world = World::with(|tables| {
        statues(tables);
        let promise = promise(STATUE, 6, 1, now() + 500);
        tables.promises.0.insert(STATUE, promise);
        let given = achievement(6, "SelfModDoorModeSeen", &[(1, 0)]);
        tables.achieved.achievements.push(given);
    })
    .await;
    let mut one = inside(&world, 1).await;
    did(&mut one, ["", "", "room.settings.doormode.seen"]).await;
    assert_eq!(
        told_of_keeping(&mut one).await,
        ["ny_resolution", "ACH_Some1"]
    );
    outcome(&world, STATUE, Engraving::KEPT).await;
}

#[tokio::test]
async fn a_promise_that_is_too_late_is_broken_and_makes_room_for_another() {
    let world = World::with(|tables| {
        statues(tables);
        let open = promise(STATUE, 5, 2, now() - 5);
        let state = "1\tACH_RoomEntry2\tuser-1\t1-1-2026\t5";
        state.clone_into(&mut tables.furniture.get_mut(&STATUE).unwrap().state);
        tables.promises.0.insert(STATUE, open);
    })
    .await;
    let mut one = inside(&world, 1).await;
    outcome(&world, STATUE, Engraving::BROKEN).await;
    look(&mut one, 0).await;
    assert_eq!(choices(&mut one).await.len(), 3);
    outcome(&world, STATUE, Engraving::NONE).await;
}
