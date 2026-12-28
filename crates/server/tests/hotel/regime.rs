//! Who may do what in a room, and who has to go.

use std::time::Duration;

use polaris_protocol::PacketReader;
use polaris_server::account::Grant;
use polaris_server::room::{GroupRank, RoomGroup};
use polaris_server::sample;

use crate::achievements::count;
use crate::estate::some_rooms;
use crate::memory::Tables;
use crate::world::{Client, World, number};

const FRONT: u16 = 122;
const IS_OWNER: u16 = 339;
const DESCRIBED: u16 = 687;
const RIGHTS: u16 = 780;
const SILENT_FOR: u16 = 826;
const REFUSED: u16 = 899;
const HOLDERS: u16 = 1284;
const TAKEN: u16 = 1327;
const TALK: u16 = 1446;
const ERROR: u16 = 1600;
const STATUS: u16 = 1640;
const BANNED: u16 = 1869;
const GIVEN: u16 = 2088;
const WHISPER: u16 = 2704;
const ROOM_MUTED: u16 = 2533;
const PARDONED: u16 = 3429;

const HOUR: &str = "RWUAM_BAN_USER_HOUR";

/// Asks something of numbers alone.
async fn ask(client: &mut Client, header: u16, numbers: &[i32]) {
    client
        .say(header, |body| {
            for &number in numbers {
                body.write_i32(number);
            }
        })
        .await;
}

async fn ban(client: &mut Client, user: i32, room: i32, length: &str) {
    client
        .say(1477, |body| {
            body.write_i32(user);
            body.write_i32(room);
            body.write_string(length).unwrap();
        })
        .await;
}

async fn talk(client: &mut Client, text: &str) {
    client
        .say(1314, |body| {
            body.write_string(text).unwrap();
            body.write_i32(0);
            body.write_string("").unwrap();
        })
        .await;
}

/// Waits until asking for the same again is not a client that stutters.
async fn as_people_do() {
    tokio::time::sleep(Duration::from_millis(1_050)).await;
}

/// The people on a list.
fn people(body: &[u8]) -> Vec<(i32, String)> {
    let mut body = PacketReader::new(body);
    assert_eq!(body.read_i32().unwrap(), 1);
    (0..body.read_i32().unwrap())
        .map(|_| {
            (
                body.read_i32().unwrap(),
                body.read_string().unwrap().into_owned(),
            )
        })
        .collect()
}

fn named(users: &[i32]) -> Vec<(i32, String)> {
    let named = users.iter().map(|&user| (user, format!("user-{user}")));
    named.collect()
}

/// Which room, and whom it is about.
fn about(body: &[u8]) -> (i32, i32) {
    let mut body = PacketReader::new(body);
    (body.read_i32().unwrap(), body.read_i32().unwrap())
}

/// A user whose rank holds something.
fn holding(tables: &mut Tables, user: i32, permission: &str) {
    let mut account = sample::account(user);
    let permissions = &mut account.rank.permissions;
    permissions.insert(permission.to_owned(), Grant::Held);
    let ticket = format!("a-ticket-for-{user}");
    tables.tickets.insert(ticket, account);
}

/// Users who are in room 1, the first of them its owner if it is user 1, with all read that they are told
/// of each other.
async fn gathered<const N: usize>(world: &World, users: [i32; N]) -> [Client; N] {
    let mut clients = Vec::new();
    for user in users {
        let mut client = world.log_in(user).await;
        client.go_to(1).await;
        clients.push(client);
    }
    for client in &mut clients {
        client.so_far().await;
    }
    clients
        .try_into()
        .unwrap_or_else(|_| panic!("everybody is there"))
}

#[tokio::test]
async fn whoever_is_given_rights_has_them_until_they_are_taken() {
    let world = World::with(some_rooms).await;
    let [mut owner, mut guest] = gathered(&world, [1, 7]).await;

    ask(&mut owner, 808, &[7]).await;
    assert_eq!(number(&guest.until(RIGHTS).await), 1);
    assert_eq!(about(&owner.until(GIVEN).await), (1, 7));
    let status = guest.until(STATUS).await;
    let status = String::from_utf8_lossy(&status).into_owned();
    assert!(status.contains("flatctrl 1"), "{status}");
    assert!(world.change(|tables| tables.standing(1, 7).has_rights));
    ask(&mut owner, 3385, &[1]).await;
    assert_eq!(people(&owner.until(HOLDERS).await), named(&[7]));

    // They have them when they come back, and may see who is banned, but not who has rights.
    guest.say(105, |_| {}).await;
    as_people_do().await;
    guest.ask_for_room(1, "").await;
    assert_eq!(number(&guest.until(RIGHTS).await), 1);
    guest.say(2300, |_| {}).await;
    guest.until(DESCRIBED).await;
    guest.so_far().await;
    owner.so_far().await;
    ask(&mut guest, 3385, &[1]).await;
    ask(&mut guest, 808, &[7]).await;
    assert!(!guest.so_far().await.contains(&HOLDERS));

    // With those of somebody who has none, which is no news to anybody else.
    ask(&mut owner, 2064, &[2, 7, 8]).await;
    assert_eq!(about(&owner.until(TAKEN).await), (1, 7));
    assert_eq!(number(&guest.until(RIGHTS).await), 0);
    assert!(!owner.so_far().await.contains(&TAKEN));
    assert!(!world.change(|tables| tables.standing(1, 7).has_rights));
}

#[tokio::test]
async fn an_owner_is_told_who_has_rights_on_coming_in() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.standing(1, 7).has_rights = true;
        tables.standing(1, 12).has_rights = true;
    })
    .await;
    let mut owner = world.log_in(1).await;
    owner.ask_for_room(1, "").await;
    owner.until(IS_OWNER).await;
    assert_eq!(number(&owner.until(RIGHTS).await), 5);
    assert_eq!(people(&owner.until(HOLDERS).await), named(&[12, 7]));
    let mut guest = world.log_in(7).await;
    guest.go_to(1).await;
    ask(&mut guest, 3385, &[1]).await;
    assert!(!guest.so_far().await.contains(&HOLDERS));
}

#[tokio::test]
async fn a_friend_need_not_be_there_to_be_given_rights() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.friends.push((9, 1));
    })
    .await;
    let [mut owner] = gathered(&world, [1]).await;
    ask(&mut owner, 808, &[8]).await;
    ask(&mut owner, 808, &[9]).await;
    let given = owner.until(GIVEN).await;
    assert_eq!(about(&given), (1, 9));
    let mut given = PacketReader::new(&given);
    let _ = (given.read_i32(), given.read_i32());
    assert_eq!(given.read_string().unwrap(), "user-9");
    assert!(!world.change(|tables| tables.standing(1, 8).has_rights));
    assert!(world.change(|tables| tables.standing(1, 9).has_rights));
}

#[tokio::test]
async fn what_somebody_has_put_down_goes_with_their_rights_if_they_are_there() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.catalogue.push(sample::article(1));
        for (id, owner, y) in [(71, 7, 3), (81, 8, 4), (91, 9, 5), (11, 1, 1)] {
            let mut item = sample::stored(id, owner);
            (item.place.room, item.place.x, item.place.y) = (1, 1, y);
            tables.furniture.insert(id, item);
            tables.standing(1, owner).has_rights = true;
        }
    })
    .await;
    let [mut owner, mut guest] = gathered(&world, [1, 7]).await;

    // Somebody who is away leaves behind what is theirs, unless everybody loses their rights.
    ask(&mut owner, 2064, &[1, 8]).await;
    owner.until(TAKEN).await;
    ask(&mut guest, 3182, &[2]).await;
    assert!(!guest.so_far().await.contains(&RIGHTS));
    as_people_do().await;
    ask(&mut guest, 3182, &[1]).await;
    owner.until(TAKEN).await;
    world.stored(71, 0).await;
    assert_eq!(world.stored(81, 1).await.owner, 8);

    ask(&mut owner, 2683, &[2]).await;
    ask(&mut owner, 2683, &[1]).await;
    world.stored(91, 0).await;
    world.stored(81, 1).await;
    assert_eq!(people(&owner.until(HOLDERS).await), named(&[]));
    let left = world.change(|tables| tables.standings.values().any(|of| of.has_rights));
    assert!(!left);
}

#[tokio::test]
async fn nobody_gives_up_what_is_theirs() {
    let world = World::with(some_rooms).await;
    let [mut owner, mut guest] = gathered(&world, [1, 7]).await;
    ask(&mut owner, 3182, &[1]).await;
    ask(&mut guest, 3182, &[1]).await;
    assert!(!owner.so_far().await.contains(&RIGHTS));
    assert!(!guest.so_far().await.contains(&RIGHTS));
}

#[tokio::test]
async fn people_are_shown_out_by_whom_the_room_leaves_it_to() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.standing(1, 7).has_rights = true;
        holding(tables, 9, "acc_unkickable");
        count(tables, &["SelfModKickSeen"]);
    })
    .await;
    let [mut owner, mut helper, mut guest, mut staff] = gathered(&world, [1, 7, 8, 9]).await;

    // Only its owner, as it is.
    ask(&mut helper, 1320, &[8]).await;
    helper.so_far().await;
    assert!(!guest.so_far().await.contains(&ERROR));
    ask(&mut helper, 1320, &[9]).await;
    let told = helper.until(WHISPER).await;
    assert!(String::from_utf8_lossy(&told).contains("user-9 is unkickable!"));
    ask(&mut owner, 1320, &[9]).await;
    owner.until(WHISPER).await;
    assert!(!staff.so_far().await.contains(&ERROR));

    ask(&mut owner, 1320, &[8]).await;
    assert_eq!(number(&guest.until(ERROR).await), 4008);
    guest.until(FRONT).await;
    let kicks = |tables: &Tables| [1, 7].map(|user| tables.achieved.of(user, "SelfModKickSeen"));
    world.keeps(kicks, [1, 0]).await;
    // They may come back.
    as_people_do().await;
    guest.go_to(1).await;
    // Nobody shows out an owner.
    ask(&mut owner, 1320, &[1]).await;
    assert!(!owner.so_far().await.contains(&ERROR));
}

#[tokio::test]
async fn whoever_is_banned_is_gone_and_stays_out_until_they_are_let_in() {
    let looks = ["SelfModDoorModeSeen", "SelfModChatHearRangeSeen"];
    let world = World::with(|tables| {
        some_rooms(tables);
        count(tables, &looks);
    })
    .await;
    let [mut owner, mut guest] = gathered(&world, [1, 7]).await;
    ask(&mut owner, 2267, &[1]).await;
    ban(&mut guest, 1, 1, HOUR).await;
    ban(&mut owner, 7, 2, HOUR).await;
    ban(&mut owner, 7, 1, "RWUAM_BAN_USER_YEAR").await;
    let heard = owner.so_far().await;
    assert!(!heard.contains(&BANNED), "nobody is banned");
    assert_eq!(guest.so_far().await, [0; 0]);

    ban(&mut owner, 7, 1, HOUR).await;
    guest.until(FRONT).await;
    assert_eq!(number(&guest.until(REFUSED).await), 4);
    world.people_in(1, 1).await;
    as_people_do().await;
    guest.ask_for_room(1, "").await;
    assert_eq!(number(&guest.until(REFUSED).await), 4);
    ask(&mut owner, 2267, &[1]).await;
    assert_eq!(people(&owner.until(BANNED).await), named(&[7]));
    let looked = |tables: &Tables| looks.map(|name| tables.achieved.of(1, name));
    world.keeps(looked, [2, 2]).await;

    ask(&mut owner, 992, &[7, 1]).await;
    assert_eq!(about(&owner.until(PARDONED).await), (1, 7));
    as_people_do().await;
    guest.go_to(1).await;
}

#[tokio::test]
async fn somebody_banned_while_the_room_is_put_up_for_them_does_not_get_in() {
    let world = World::with(some_rooms).await;
    let [mut owner] = gathered(&world, [1]).await;
    let mut guest = world.log_in(7).await;
    guest.ask_for_room(1, "").await;
    guest.until(1840).await;
    world.change(|tables| tables.ranks_of.insert(7, 1));
    ban(&mut owner, 7, 1, HOUR).await;
    for _ in 0..500 {
        if world.change(|tables| tables.standing(1, 7).is_banned) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    owner.so_far().await;
    guest.say(2300, |_| {}).await;
    assert_eq!(number(&guest.until(REFUSED).await), 4);
    guest.until(FRONT).await;
}

#[tokio::test]
async fn those_who_are_away_are_banned_as_far_as_they_can_be() {
    let world = World::with(|tables| {
        some_rooms(tables);
        let boss = sample::account(1).rank;
        let mut boss = polaris_server::account::Rank { id: 7, ..boss };
        let unkickable = "acc_unkickable".to_owned();
        boss.permissions.insert(unkickable, Grant::Held);
        tables.ranks = polaris_server::account::Ranks::new(
            [sample::account(1).rank, boss],
            std::collections::HashMap::new(),
        );
        tables.ranks_of.extend([(20, 1), (21, 7)]);
    })
    .await;
    let [mut owner] = gathered(&world, [1]).await;
    for user in [20, 21, 22, 1] {
        ban(&mut owner, user, 1, HOUR).await;
    }
    ask(&mut owner, 2267, &[1]).await;
    assert_eq!(people(&owner.until(BANNED).await), named(&[20]));
}

#[tokio::test]
async fn whoever_is_muted_in_a_room_is_not_heard_there() {
    let world = World::with(|tables| {
        some_rooms(tables);
        count(tables, &["SelfModMuteSeen"]);
        holding(tables, 9, "acc_ambassador");
        tables.ranks = polaris_server::account::Ranks::new(
            [1, 7].map(|id| polaris_server::account::Rank {
                id,
                ..sample::account(1).rank
            }),
            std::collections::HashMap::new(),
        );
        let ambassador = tables.tickets.get_mut("a-ticket-for-9").unwrap();
        ambassador.rank.id = 7;
    })
    .await;
    let [mut owner, mut guest, mut ambassador] = gathered(&world, [1, 7, 9]).await;
    ask(&mut owner, 3485, &[7, 1, 1441]).await;
    ask(&mut owner, 3485, &[7, 2, 5]).await;
    ask(&mut guest, 3485, &[9, 1, 5]).await;
    owner.so_far().await;
    assert_eq!(guest.so_far().await, [0; 0]);

    ask(&mut owner, 3485, &[7, 1, 5]).await;
    let mutes = |tables: &Tables| [1, 7].map(|user| tables.achieved.of(user, "SelfModMuteSeen"));
    world.keeps(mutes, [1, 0]).await;
    assert_eq!(number(&guest.until(SILENT_FOR).await), 300);
    talk(&mut guest, "hello").await;
    let left = number(&guest.until(SILENT_FOR).await);
    assert!((290..=300).contains(&left), "{left}");
    assert!(!owner.so_far().await.contains(&TALK));

    // It holds when they come back, and not for whoever has rights.
    guest.say(105, |_| {}).await;
    as_people_do().await;
    guest.go_to(1).await;
    talk(&mut guest, "hello").await;
    guest.until(SILENT_FOR).await;
    ask(&mut owner, 808, &[7]).await;
    guest.until(RIGHTS).await;
    talk(&mut guest, "hello").await;
    guest.until(TALK).await;
    ask(&mut owner, 2064, &[1, 7]).await;
    guest.until(RIGHTS).await;

    ask(&mut guest, 3302, &[7, 1]).await;
    talk(&mut guest, "hello").await;
    guest.until(SILENT_FOR).await;
    ask(&mut ambassador, 3302, &[7, 1]).await;
    ambassador.so_far().await;
    talk(&mut guest, "hello").await;
    guest.until(TALK).await;
}

#[tokio::test]
async fn a_whole_room_is_muted_by_whoever_has_rights_there() {
    let world = World::with(|tables| {
        some_rooms(tables);
        tables.rooms.get_mut(&1).unwrap().group = Some(RoomGroup {
            id: 3,
            name: "Group".to_owned(),
            badge: String::new(),
            members_decorate: true,
        });
        tables.standing(1, 7).group = Some(GroupRank::Member);
    })
    .await;
    let [mut owner, mut member, mut guest] = gathered(&world, [1, 7, 8]).await;
    ask(&mut guest, 3637, &[]).await;
    assert_eq!(guest.so_far().await, [0; 0]);
    ask(&mut member, 3637, &[]).await;
    assert_eq!(owner.until(ROOM_MUTED).await, [1]);
    assert_eq!(guest.until(ROOM_MUTED).await, [1]);
    talk(&mut guest, "hello").await;
    guest.so_far().await;
    assert!(!owner.so_far().await.contains(&TALK));
    ask(&mut owner, 3637, &[]).await;
    assert_eq!(guest.until(ROOM_MUTED).await, [0]);
    talk(&mut guest, "hello").await;
    owner.until(TALK).await;
}
