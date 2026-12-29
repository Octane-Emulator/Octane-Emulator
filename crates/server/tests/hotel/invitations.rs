//! Asking others to join a group, and looking through the groups there are.

use std::time::Duration;

use octane_protocol::PacketReader;
use octane_server::friend::Friend;
use octane_server::guild::invitation::{Invitation, Openness as MayAsk, Search, affairs, packet};
use octane_server::guild::{Guild, Openness, Tie};
use octane_server::sample;

use crate::guilds::{ask, enter, house, info, tie, with_guild};
use crate::memory::{Memory, Tables};
use crate::people::{now, with};
use crate::world::{Client, World, number};

/// As long as a client has to wait before it asks the same again.
const PAUSE: Duration = Duration::from_millis(260);

const CHANGED: u16 = 1022;
const INFO: u16 = 1702;
const COUNT: u16 = 1937;
const SENT: u16 = 2326;
const RESULT: u16 = 2354;
const SETTINGS: u16 = 3946;
const MEMBERS: u16 = 1200;
const FOUND: u16 = 9501;

/// The numbers a packet begins with.
fn numbers<const COUNT: usize>(body: &[u8]) -> [i32; COUNT] {
    let mut body = PacketReader::new(body);
    std::array::from_fn(|_| body.read_i32().unwrap())
}

/// Gives each of these users just these friends.
fn friends(tables: &mut Tables, who: &[(i32, &[i32])]) {
    for &(user, friends) in who {
        with(tables, user, |account| {
            let friends = friends.iter().map(|&id| Friend::new(&sample::account(id)));
            account.friends.friends = friends.map(|friend| (friend.id, friend)).collect();
        });
    }
}

/// Group 3 of user 1, whose friends users 7 and 8 are. User 8 is in no group.
fn hotel(tables: &mut Tables) {
    with_guild(tables);
    friends(tables, &[(1, &[7, 8]), (7, &[1, 8]), (8, &[1, 7])]);
}

fn invitation(id: i32, guild: i32, user: i32) -> Invitation {
    Invitation {
        id,
        guild,
        user,
        inviter: 1,
        inviter_name: "user-1".to_owned(),
        room: 0,
        since: 1000,
    }
}

#[tokio::test]
async fn a_friend_is_asked_and_joins_however_the_group_is_set() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.guilds.get_mut(&3).unwrap().openness = Openness::Closed;
    })
    .await;
    let mut guest = world.log_in(8).await;
    guest.go_to(1).await;
    let [mut owner] = enter(&world, [1]).await;
    ask(&mut owner, 2711, &[3, 8]).await;
    assert_eq!(numbers(&owner.until(SENT).await), [3, 8, 0]);
    // It is the first, and the only one they have.
    assert_eq!(numbers(&guest.until(CHANGED).await), [0, 1, 3, 1, 0, 3]);

    ask(&mut guest, 187, &[1, 0]).await;
    assert_eq!(info(&guest.until(INFO).await).2, 1);
    let body = guest.until(RESULT).await;
    assert_eq!(numbers(&body), [1, 3, 0, 0]);
    assert_eq!(world.change(|tables| tables.ties[&(3, 8)].0), Tie::Member);
    tokio::time::sleep(PAUSE).await;
    ask(&mut guest, 187, &[1, 0]).await;
    assert_eq!(numbers(&guest.until(RESULT).await), [1, 0, 0, 1]);
}

/// What comes of asking user 8 to join group 3.
async fn outcome(tables: impl FnOnce(&mut Tables), by: i32) -> i32 {
    let world = World::open(house(), |all| {
        hotel(all);
        tables(all);
    })
    .await;
    let mut client = world.log_in(by).await;
    ask(&mut client, 2711, &[3, 8]).await;
    let [guild, user, outcome] = numbers(&client.until(SENT).await);
    assert_eq!((guild, user), (3, 8));
    outcome
}

#[tokio::test]
async fn not_everybody_is_asked_by_everybody() {
    let blocked = outcome(|tables| tables.blocked.push((8, 1)), 1);
    let nobody = outcome(
        |tables| tables.may_be_invited.extend([(8, MayAsk::Nobody)]),
        1,
    );
    let close = outcome(
        |tables| tables.may_be_invited.extend([(8, MayAsk::Close)]),
        1,
    );
    let is_in = outcome(|tables| tie(tables, 8, Tie::Member), 1);
    let was_asked = outcome(|tables| tables.invitations.push(invitation(1, 3, 8)), 1);
    let member = outcome(|_| {}, 7);
    let admin = outcome(|tables| tie(tables, 7, Tie::Admin), 7);
    let of_closed = outcome(
        |tables| {
            tie(tables, 7, Tie::Admin);
            tables.guilds.get_mut(&3).unwrap().openness = Openness::Closed;
        },
        7,
    );
    let gone = outcome(|tables| drop(tables.guilds.remove(&3)), 1);
    let stranger = outcome(|tables| friends(tables, &[(1, &[7])]), 1);
    assert_eq!(blocked.await, 15);
    assert_eq!(nobody.await, 11);
    assert_eq!(close.await, 11);
    assert_eq!(is_in.await, 9);
    assert_eq!(was_asked.await, 12);
    assert_eq!(member.await, 3);
    assert_eq!(admin.await, 0);
    assert_eq!(of_closed.await, 16);
    assert_eq!(gone.await, 2);
    assert_eq!(stranger.await, 13);
}

#[tokio::test]
async fn whoever_is_in_the_room_of_a_group_can_be_asked_there() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        friends(tables, &[(1, &[]), (8, &[])]);
        tables.may_be_invited.insert(8, MayAsk::Nobody);
    })
    .await;
    let [mut owner, mut guest] = enter(&world, [1, 8]).await;
    ask(&mut owner, 1451, &[8]).await;
    assert_eq!(numbers(&owner.until(SENT).await), [3, 8, 0]);
    assert_eq!(numbers(&guest.until(CHANGED).await), [0, 1, 3, 1, 1]);
    ask(&mut guest, 187, &[1, 1]).await;
    assert_eq!(numbers(&guest.until(RESULT).await), [1, 3, 1, 0]);

    // Not once more so soon, and nobody who is not there.
    tokio::time::sleep(PAUSE).await;
    ask(&mut owner, 1451, &[8]).await;
    assert_eq!(numbers(&owner.until(SENT).await), [3, 8, 14]);
    tokio::time::sleep(PAUSE).await;
    ask(&mut owner, 1451, &[7]).await;
    assert_eq!(numbers(&owner.until(SENT).await), [3, 7, 1]);
}

#[tokio::test]
async fn an_invitation_is_cancelled_or_goes_with_the_group() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.invitations = vec![invitation(1, 3, 8), invitation(2, 3, 7)];
        tables.ties.remove(&(3, 7));
        tables.standing(1, 7).group = None;
        with(tables, 7, |account| account.guilds.clear());
    })
    .await;
    let [mut owner, mut first, mut second] = enter(&world, [1, 8, 7]).await;
    owner
        .say(312, |body| {
            body.write_i32(3);
            body.write_i32(0);
            body.write_string("").unwrap();
            body.write_i32(4);
        })
        .await;
    owner.until(MEMBERS).await;
    ask(&mut first, 2411, &[3, 2]).await;
    assert_eq!(numbers(&first.until(RESULT).await), [2, 3, 2, 3]);
    ask(&mut owner, 2411, &[3, 1]).await;
    assert_eq!(numbers(&owner.until(RESULT).await), [1, 3, 2, 0]);
    assert_eq!(numbers(&first.until(CHANGED).await), [1, 1, 3, 0]);

    ask(&mut owner, 1134, &[3]).await;
    assert_eq!(numbers(&second.until(CHANGED).await), [1, 2, 3, 0]);
    assert_eq!(world.change(|tables| tables.invitations.len()), 0);
}

#[tokio::test]
async fn whoever_joins_by_themselves_needs_no_invitation() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.invitations = vec![invitation(1, 3, 8), invitation(2, 9, 8)];
    })
    .await;
    let mut guest = world.log_in(8).await;
    ask(&mut guest, 998, &[3]).await;
    assert_eq!(numbers(&guest.until(CHANGED).await), [1, 1, 3, 1]);
    ask(&mut guest, 757, &[]).await;
    assert_eq!(numbers(&guest.until(RESULT).await), [0, 0, 3, 0]);
    assert_eq!(world.change(|tables| tables.invitations.len()), 0);
}

#[tokio::test]
async fn whoever_is_let_in_needs_no_invitation() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        tables.guilds.get_mut(&3).unwrap().openness = Openness::Exclusive;
        tables.invitations = vec![invitation(1, 3, 8), invitation(2, 9, 8)];
    })
    .await;
    let mut guest = world.log_in(8).await;
    ask(&mut guest, 998, &[3]).await;
    guest.until(INFO).await;
    assert_eq!(world.change(|tables| tables.invitations.len()), 2);
    let [mut owner] = enter(&world, [1]).await;
    ask(&mut owner, 3386, &[3, 8]).await;
    assert_eq!(numbers(&guest.until(CHANGED).await), [1, 1, 3, 1]);
    let left = world.change(|tables| tables.invitations.clone());
    assert_eq!(left, [invitation(2, 9, 8)]);
}

#[tokio::test]
async fn whoever_comes_in_is_told_how_many_invitations_they_have() {
    let world = World::with(|tables| {
        let mut account = sample::account(8);
        account.invitations = 3;
        tables.tickets.insert("a-ticket".to_owned(), account);
    })
    .await;
    let mut guest = world.connect().await;
    guest.offer("a-ticket").await;
    assert_eq!(number(&guest.until(COUNT).await), 3);
}

#[tokio::test]
async fn somebody_says_who_may_ask_them() {
    let world = World::open(house(), hotel).await;
    let mut client = world.log_in(8).await;
    ask(&mut client, 9500, &[]).await;
    assert_eq!(numbers(&client.until(SETTINGS).await), [0, 0]);
    ask(&mut client, 9499, &[2]).await;
    assert_eq!(numbers(&client.until(SETTINGS).await), [0, 2]);
    tokio::time::sleep(2 * PAUSE).await;
    ask(&mut client, 9499, &[3]).await;
    assert_eq!(numbers(&client.until(SETTINGS).await), [7, 2]);
}

/// Which groups somebody finds: what came of it, how many there are, and those they are told of.
async fn search(client: &mut Client, shelf: i32, query: &str) -> (i32, i32, i32) {
    tokio::time::sleep(PAUSE).await;
    client
        .say(2562, |body| {
            for number in [77, shelf, 0, 5] {
                body.write_i32(number);
            }
            body.write_string(query).unwrap();
        })
        .await;
    let body = client.until(FOUND).await;
    let mut body = PacketReader::new(&body);
    let [request, outcome, told, chunk, size] = std::array::from_fn(|_| body.read_i32().unwrap());
    assert_eq!((request, told, chunk, size), (77, shelf, 0, 100));
    assert_eq!(body.read_string().unwrap(), query);
    (outcome, body.read_i32().unwrap(), body.read_i32().unwrap())
}

#[tokio::test]
async fn groups_are_found_by_what_somebody_is_to_them() {
    let world = World::open(house(), |tables| {
        hotel(tables);
        let another = Guild {
            id: 4,
            name: "Another".to_owned(),
            owner: 9,
            room: 2,
            ..Guild::default()
        };
        tables.guilds.insert(4, another);
        tables.ties.insert((4, 9), (Tie::Owner, now()));
        tables.invitations.push(invitation(1, 4, 1));
    })
    .await;
    let mut client = world.log_in(1).await;
    assert_eq!(search(&mut client, 0, "").await, (0, 1, 1));
    assert_eq!(search(&mut client, 0, "another").await, (0, 0, 0));
    assert_eq!(search(&mut client, 1, "GROUP").await, (0, 1, 1));
    assert_eq!(search(&mut client, 2, "").await, (0, 0, 0));
    assert_eq!(search(&mut client, 3, "").await, (0, 1, 1));
    assert_eq!(search(&mut client, 4, "").await, (0, 1, 1));
    assert_eq!(search(&mut client, 5, "").await, (0, 2, 2));
    assert_eq!(search(&mut client, 6, "").await, (7, 0, 0));
}

/// The groups, and what user 8 is to them, of which the emulator's answers tell.
fn listed(tables: &mut Tables) {
    let names = ["beta", "Alpha", "ÉTÉ", "alpha", "Zed", "été", "_x"];
    for (id, name) in (1..).zip(names) {
        let mut room = sample::room(40 + id);
        room.name = format!("Room {id}");
        tables.rooms.insert(room.id, room);
        let guild = Guild {
            id,
            name: name.to_owned(),
            description: "What <we> do\nhere".to_owned(),
            openness: Openness::Open,
            badge: "b001020".to_owned(),
            room: 40 + id,
            owner: 77,
            ..Guild::default()
        };
        tables.guilds.insert(id, guild);
        let ours = [
            (Tie::Owner, 50),
            (Tie::Admin, 40),
            (Tie::Member, 60),
            (Tie::Admin, 40),
            (Tie::Member, 10),
            (Tie::Member, 99),
        ];
        let place = usize::try_from(id - 1).unwrap();
        if let Some(&tie) = ours.get(place) {
            tables.ties.insert((id, 8), tie);
        }
        // There are others in it, as many as the emulator was told.
        let others = 12 + (place * 5) % 4 - usize::from(place < ours.len());
        for user in (1000..).take(others) {
            tables.ties.insert((id, user), (Tie::Member, 0));
        }
    }
    tables.ties.insert((99, 8), (Tie::Member, 1));
    let asked = |id, guild, inviter, name: &str| Invitation {
        inviter,
        inviter_name: name.to_owned(),
        ..invitation(id, guild, 8)
    };
    tables.invitations = vec![
        asked(7, 2, 0, ""),
        asked(8, 99, 3, "Ada"),
        asked(9, 7, 3, "Ada"),
    ];
}

#[test]
fn groups_are_listed_as_by_the_emulator() {
    let path = std::env::var("OCTANE_GUILDS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/guilds.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let store = Memory::default();
    listed(&mut store.tables().unwrap());
    let mut compared = 0;
    for line in golden.lines() {
        let Some(line) = line.strip_prefix("found ") else {
            continue;
        };
        let (what, theirs) = line.split_once('\t').unwrap();
        let [shelf, order, chunk, query] =
            what.splitn(4, '/').collect::<Vec<_>>().try_into().unwrap();
        let search = Search {
            request: 77,
            shelf: shelf.parse().unwrap(),
            chunk: chunk.parse().unwrap(),
            query: query.to_owned(),
            order: order.parse().unwrap(),
        };
        // Which groups are popular or new was made up for the emulator.
        if [4, 5].contains(&search.shelf) && search.chunk >= 0 {
            continue;
        }
        let found = affairs::search(&store, search, 8, 0);
        let packet = packet::found(&found, "UTC").unwrap();
        let ours = packet
            .frame()
            .iter()
            .fold(String::new(), |hex, b| format!("{hex}{b:02x}"));
        assert_eq!(ours, theirs, "{what}");
        compared += 1;
    }
    assert!(compared > 30);
}
