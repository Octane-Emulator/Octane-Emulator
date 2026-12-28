//! The window about somebody, over a connection.

use polaris_game::room::profile::Backdrop;
use polaris_protocol::PacketReader;
use polaris_server::profile::{Bond, Gallery, Part, Portrait, Reserve};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World, number};

const PORTRAIT: u16 = 3898;
const BONDS: u16 = 2016;
const LOOKS: u16 = 3920;
const BLOCKED: u16 = 2649;
const BLOCKING: u16 = 366;
const LIKES: u16 = 513;

fn hotel(tables: &mut Tables) {
    rooms(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    let bond = |relation, friend| Bond {
        relation,
        friend,
        name: format!("friend {friend}"),
        figure: "hd-1".to_owned(),
    };
    tables
        .bonds
        .insert(9, (false, vec![bond(1, 4), bond(1, 5), bond(3, 6)]));
    tables.bonds.insert(8, (true, vec![bond(1, 4)]));
    for (id, name) in [(1, "stale"), (9, "Away")] {
        tables.portraits.push(Portrait {
            id,
            name: name.to_owned(),
            friends: 3,
            ..Portrait::default()
        });
    }
    let free = Reserve::default();
    let for_club = Reserve {
        is_for_club: true,
        ..free
    };
    tables.gallery = Gallery::new([((Part::Background, 4), free), ((Part::Stand, 2), for_club)]);
}

/// Who it is about, and what they are called.
async fn portrait(client: &mut Client) -> (i32, String) {
    let told = client.until(PORTRAIT).await;
    let mut body = PacketReader::new(&told);
    (
        body.read_i32().unwrap(),
        body.read_string().unwrap().into_owned(),
    )
}

async fn look_up(client: &mut Client, user: i32) {
    client
        .say(3265, |body| {
            body.write_i32(user);
            body.write_bool(true);
        })
        .await;
}

async fn pause() {
    tokio::time::sleep(std::time::Duration::from_millis(520)).await;
}

#[tokio::test]
async fn whoever_is_there_is_told_of_as_they_are_now() {
    let world = World::with(hotel).await;
    let [mut one, _two] = together(&world).await;
    look_up(&mut one, 1).await;
    assert_eq!(portrait(&mut one).await, (1, "user-1".to_owned()));
    one.say(2249, |body| body.write_string("Away").unwrap())
        .await;
    assert_eq!(portrait(&mut one).await, (9, "Away".to_owned()));
    pause().await;
    one.say(2249, |body| body.write_string("USER-1").unwrap())
        .await;
    assert_eq!(portrait(&mut one).await, (1, "user-1".to_owned()));
    // Of nobody nothing is said.
    pause().await;
    look_up(&mut one, 77).await;
    one.say(2138, |body| body.write_i32(9)).await;
    let told = one.until(BONDS).await;
    let mut body = PacketReader::new(&told);
    let [who, kinds, hearts, count] = [(); 4].map(|()| body.read_i32().unwrap());
    assert_eq!((who, kinds, hearts, count), (9, 2, 1, 2));
    assert!([4, 5].contains(&body.read_i32().unwrap()));
    one.say(2138, |body| body.write_i32(8)).await;
    let told = one.until(BONDS).await;
    assert_eq!(told[..], [0, 0, 0, 8, 0, 0, 0, 0]);
}

#[tokio::test]
async fn everybody_there_sees_what_somebody_picks_for_behind_them() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    let pick = |body: &mut polaris_protocol::PacketWriter| {
        for part in [4, 2, 0] {
            body.write_i32(part);
        }
    };
    one.say(1031, pick).await;
    let told = two.until(LOOKS).await;
    let mut body = PacketReader::new(&told);
    body.read_i32().unwrap();
    for _ in 0..3 {
        body.read_string().unwrap();
    }
    body.read_i32().unwrap();
    // The stand is for the club.
    assert_eq!([(); 2].map(|()| body.read_i32().unwrap()), [4, 0]);
    let kept = Backdrop {
        background: 4,
        ..Backdrop::default()
    };
    world
        .wait_for(|tables| {
            tables
                .settings
                .get(&1)
                .is_some_and(|it| it.backdrop == kept)
        })
        .await;
}

#[tokio::test]
async fn whoever_is_blocked_leaves_the_room_of_whoever_does_it() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    // Nobody blocks themselves.
    one.say(697, |body| body.write_i32(1)).await;
    one.say(697, |body| body.write_i32(2)).await;
    assert_eq!(one.until(BLOCKING).await[..], [0, 0, 0, 1, 0, 0, 0, 2]);
    two.until(1600).await;
    one.say(485, |_| ()).await;
    assert_eq!(one.until(BLOCKED).await[..], [0, 0, 0, 1, 0, 0, 0, 2]);
    world.wait_for(|tables| tables.blocked == [(1, 2)]).await;
    one.say(1886, |body| body.write_i32(2)).await;
    assert_eq!(number(&one.until(BLOCKING).await), 0);
    world.wait_for(|tables| tables.blocked.is_empty()).await;
}

#[tokio::test]
async fn how_somebody_likes_their_client_is_kept() {
    let world = World::with(hotel).await;
    let [mut one, _two] = together(&world).await;
    one.say(1367, |body| {
        for volume in [150, 20, -4] {
            body.write_i32(volume);
        }
    })
    .await;
    one.say(9415, |body| {
        for is_open in [false, true, true, false] {
            body.write_bool(is_open);
        }
    })
    .await;
    one.say(2388, |_| ()).await;
    let told = one.until(LIKES).await;
    let mut body = PacketReader::new(&told);
    assert_eq!([(); 3].map(|()| body.read_i32().unwrap()), [100, 20, 0]);
    let is_kept = |tables: &Tables| {
        tables.tastes.get(&1).is_some_and(|likes| {
            likes.volumes.system == 100 && likes.privacy.hides_online && likes.privacy.hides_profile
        })
    };
    world.wait_for(is_kept).await;
}
