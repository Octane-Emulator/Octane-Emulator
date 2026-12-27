//! Gates that open for some people only, as somebody hears of it who comes to them, and furniture of a group.

use std::sync::Arc;
use std::time::Duration;

use polaris_game::furniture::{Crest, CrestLook, Kind};
use polaris_protocol::PacketReader;
use polaris_server::club::{ClubCare, Membership};
use polaris_server::furniture::{Place, StoredItem};
use polaris_server::{House, sample};

use crate::guilds::{ask, house, with_guild};
use crate::memory::Tables;
use crate::people::{now, with};
use crate::world::{Client, World, number};

const NOTICE: u16 = 909;
const OPENS: u16 = 2376;
const REDRAWN: u16 = 3776;
const LET_IN: u16 = 1702;
const DOOR: (i32, i32) = (0, 1);

/// Room 1 with a gate of some kind, a square from the door, that belongs to group 3.
fn gate(tables: &mut Tables, kind: &str) {
    with_guild(tables);
    let mut article = sample::article(1);
    let definition = Arc::make_mut(&mut article.definition);
    definition.kind = Kind::named(kind);
    definition.allows_walking = true;
    definition.states = 2;
    article.is_of_a_guild = kind == "guild_gate";
    tables.catalogue.push(article);
    let look = CrestLook {
        badge: "old".to_owned(),
        colours: ("a".to_owned(), "b".to_owned()),
    };
    let gate = StoredItem {
        place: Place {
            room: 1,
            x: DOOR.0 + 1,
            y: DOOR.1,
            ..sample::stored(1, 1).place
        },
        crest: Some(Arc::new(Crest {
            guild: 3,
            look: Some(look),
        })),
        ..sample::stored(1, 1)
    };
    tables.furniture.insert(1, gate);
}

async fn walk_through(client: &mut Client) {
    client.walk(DOOR.0 + 1, DOOR.1).await;
}

/// The state a thing is said to have in a packet that describes it, and what follows of its group.
fn drawn(body: &[u8]) -> Vec<String> {
    let mut body = PacketReader::new(body);
    body.read_bytes(20).unwrap();
    body.read_string().unwrap();
    body.read_string().unwrap();
    let [_, form, count] = std::array::from_fn(|_| body.read_i32().unwrap());
    assert_eq!(form, 2);
    (0..count)
        .map(|_| body.read_string().unwrap().into_owned())
        .collect()
}

#[tokio::test]
async fn whoever_joins_a_group_comes_through_its_gate() {
    let world = World::open(house(), |tables| gate(tables, "guild_gate")).await;
    let mut guest = world.log_in(8).await;
    guest.go_to(1).await;
    walk_through(&mut guest).await;
    tokio::time::sleep(Duration::from_millis(1100)).await;
    assert!(!guest.so_far().await.contains(&OPENS));

    ask(&mut guest, 998, &[3]).await;
    guest.until(LET_IN).await;
    walk_through(&mut guest).await;
    guest.until(OPENS).await;
}

#[tokio::test]
async fn whoever_is_out_of_the_club_is_turned_away() {
    let house = House {
        club: ClubCare {
            looks_every: Some(1),
            ..ClubCare::default()
        },
        ..house()
    };
    let world = World::open(house, |tables| {
        gate(tables, "club_gate");
        with(tables, 8, |account| {
            account.club = Membership {
                until: now() + 1,
                is_open: true,
                ..Membership::default()
            };
        });
        with(tables, 1, |account| account.club = Membership::default());
    })
    .await;
    let mut never = world.log_in(1).await;
    never.go_to(1).await;
    walk_through(&mut never).await;
    assert_eq!(number(&never.until(NOTICE).await), 3);
    never.go_to(2).await;

    let mut once = world.log_in(8).await;
    once.go_to(1).await;
    world
        .wait_for(|tables| !tables.left_the_club.is_empty())
        .await;
    walk_through(&mut once).await;
    assert_eq!(number(&once.until(NOTICE).await), 3);
}

#[tokio::test]
async fn whoever_is_in_the_club_opens_its_gate() {
    let world = World::open(house(), |tables| gate(tables, "club_gate")).await;
    let mut member = world.log_in(8).await;
    member.go_to(1).await;
    walk_through(&mut member).await;
    member.until(OPENS).await;
}

#[tokio::test]
async fn furniture_of_a_group_changes_with_its_badge() {
    let world = World::open(house(), |tables| gate(tables, "guild_gate")).await;
    let mut owner = world.log_in(1).await;
    owner.go_to(1).await;
    ask(&mut owner, 1991, &[3, 6, 1, 3, 0, 2, 3, 4]).await;
    let drawn = drawn(&owner.until(REDRAWN).await);
    let badge = world.change(|tables| tables.guilds[&3].badge.clone());
    assert_eq!(drawn, ["0", "3", &badge, "part_4", "part_5"]);
}
