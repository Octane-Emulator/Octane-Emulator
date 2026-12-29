//! Having badges and wearing them, over a connection.

use polaris_protocol::PacketReader;
use polaris_server::account::{Rank, Ranks};

use crate::memory::Tables;
use crate::people::*;
use crate::world::{Client, World};

const ALL: u16 = 717;
const WORN: u16 = 1087;
const ONE: u16 = 3228;

fn hotel(tables: &mut Tables) {
    rooms(tables);
    let badges = [(1, "ACH_Login1"), (1, "ADM"), (1, "Z64"), (2, "Z64")];
    tables.badges = badges.map(|(user, code)| (user, code.to_owned())).into();
    tables.ranks = Ranks::new(
        [Rank {
            id: 7,
            badge: "ADM".to_owned(),
            ..Rank::default()
        }],
        [].into(),
    );
}

async fn wear(client: &mut Client, codes: [&str; 5]) {
    client
        .say(644, |body| {
            for (code, slot) in codes.iter().zip(1..) {
                body.write_i32(slot);
                body.write_string(code).unwrap();
            }
        })
        .await;
}

/// Whose badges these are, where they are worn, which, and how many have them.
async fn worn(client: &mut Client) -> (i32, Vec<(i32, String, i32)>) {
    let told = client.until(WORN).await;
    let mut body = PacketReader::new(&told);
    let whose = body.read_i32().unwrap();
    let count = body.read_i32().unwrap();
    let badges = (0..count).map(|_| {
        let slot = body.read_i32().unwrap();
        let code = body.read_string().unwrap().into_owned();
        let owners = body.read_i32().unwrap();
        body.read_i32().unwrap();
        (slot, code, owners)
    });
    (whose, badges.collect())
}

#[tokio::test]
async fn everybody_there_sees_which_badges_somebody_puts_on() {
    let world = World::with(hotel).await;
    let [mut one, mut two] = together(&world).await;
    // The badge of a rank they do not have is theirs no longer.
    one.say(2769, |_| {}).await;
    let told = one.until(ALL).await;
    assert_eq!(told[..4], [0, 0, 0, 2]);
    assert!(!String::from_utf8_lossy(&told).contains("ADM"));

    wear(&mut one, ["z64", "", "None", "Z64", "ACH_Login1"]).await;
    let right = (
        1,
        vec![(1, "Z64".to_owned(), 2), (5, "ACH_Login1".to_owned(), 1)],
    );
    assert_eq!(worn(&mut one).await, right);
    assert_eq!(worn(&mut two).await, right);

    let mut three = world.log_in(3).await;
    three.say(2091, |body| body.write_i32(1)).await;
    assert_eq!(worn(&mut three).await, right);
    three.say(2091, |body| body.write_i32(77)).await;
    assert_eq!(worn(&mut three).await, (77, vec![]));
    three
        .say(2895, |body| body.write_string("Z64").unwrap())
        .await;
    assert_eq!(
        three.until(ONE).await[..4],
        [0, 0, 0, 0],
        "it is not theirs"
    );
}

#[tokio::test]
async fn a_badge_that_is_thrown_away_is_gone() {
    let world = World::with(hotel).await;
    let [mut one, _two] = together(&world).await;
    let mut away = async |code: &str| {
        one.say(10_031, |body| body.write_string(code).unwrap())
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(520)).await;
        one.so_far().await
    };
    assert!(!away("none").await.contains(&WORN));
    let told = away("z64").await;
    assert!(told.contains(&717) && told.contains(&WORN), "{told:?}");
    // The badge of a rank that is not theirs was gone at the door.
    let left = |tables: &Tables| {
        tables
            .badges
            .iter()
            .map(|(who, _)| *who)
            .collect::<Vec<_>>()
    };
    world.keeps(left, vec![1, 2]).await;
}
