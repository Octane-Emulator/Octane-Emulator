//! Friends: making them, seeing where they are, and doing without them.

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::account::{Account, Grant};
use polaris_server::friend::{Friend, FriendCare, FriendList, Prospect};
use polaris_server::sample;

use crate::achievements::count;
use crate::memory::Tables;
use crate::world::{Client, World, number};

const FORWARD: u16 = 160;
const ASKERS: u16 = 280;
const OBSTACLE: u16 = 892;
const OBSTACLES: u16 = 896;
const FOUND: u16 = 973;
const MEETING_PLACE: u16 = 1210;
const LIMITS: u16 = 1605;
const ASKS: u16 = 2219;
const CHANGED: u16 = 2800;
const CANNOT_FOLLOW: u16 = 3048;
const FRIENDS: u16 = 3130;

/// These users, of whom each has the others that are named with it as friends.
pub(crate) fn people(
    who: &[(i32, &[i32])],
    change: impl Fn(&mut Account),
) -> impl FnOnce(&mut Tables) {
    let mut accounts = Vec::new();
    for (user, friends) in who {
        let mut account = sample::account(*user);
        for friend in *friends {
            let friend = Friend::new(&sample::account(*friend));
            account.friends.friends.insert(friend.id, friend);
        }
        change(&mut account);
        let list = std::mem::take(&mut account.friends);
        let friends = list.friends.into_values().collect();
        account.friends = FriendList::new(friends, list.headings, list.most, &account.rank);
        accounts.push(account);
    }
    move |tables| {
        for id in 1..=2 {
            tables.rooms.insert(id, sample::room(id));
        }
        for account in accounts {
            let mut friends: Vec<i32> = account.friends.friends.keys().copied().collect();
            friends.retain(|&friend| friend > account.id);
            let pair = |friend| (account.id, friend);
            tables.friends.extend(friends.into_iter().map(pair));
            let ticket = format!("a-ticket-for-{}", account.id);
            tables.tickets.insert(ticket, account);
        }
    }
}

pub(crate) const fn nothing(_: &mut Account) {}

pub(crate) fn grant(account: &mut Account, permission: &str) {
    let permissions = &mut account.rank.permissions;
    permissions.insert(permission.to_owned(), Grant::Held);
}

async fn about(client: &mut Client, header: u16, users: &[i32]) {
    client
        .say(header, |body| {
            body.write_i32(i32::try_from(users.len()).unwrap());
            for &user in users {
                body.write_i32(user);
            }
        })
        .await;
}

async fn ask(client: &mut Client, name: &str) {
    client
        .say(3157, |body| body.write_string(name).unwrap())
        .await;
}

async fn named(client: &mut Client, header: u16, name: &str) {
    client
        .say(header, |body| body.write_string(name).unwrap())
        .await;
}

/// What is said to be different about friends: the headings there are, and of each friend what it is
/// about them, who, whether they are in and in a room, their heading and what they are.
type News = (Vec<(i32, String)>, Vec<(i32, i32, bool, bool, i32, i16)>);

async fn news(client: &mut Client) -> News {
    let body = client.until(CHANGED).await;
    let mut body = PacketReader::new(&body);
    let headings = (0..body.read_i32().unwrap())
        .map(|_| {
            let id = body.read_i32().unwrap();
            (id, body.read_string().unwrap().into_owned())
        })
        .collect();
    let mut friends = Vec::new();
    for _ in 0..body.read_i32().unwrap() {
        let (what, who) = (body.read_i32().unwrap(), body.read_i32().unwrap());
        if what < 0 {
            friends.push((what, who, false, false, 0, 0));
            continue;
        }
        let (_, is_in, is_in_room, heading, relation) = friend(&mut body);
        friends.push((what, who, is_in, is_in_room, heading, relation));
    }
    (headings, friends)
}

/// The rest of a friend, after who it is.
fn friend(body: &mut PacketReader<'_>) -> (String, bool, bool, i32, i16) {
    let name = body.read_string().unwrap().into_owned();
    body.read_i32().unwrap();
    let (is_in, is_in_room) = (body.read_bool().unwrap(), body.read_bool().unwrap());
    body.read_string().unwrap();
    let heading = body.read_i32().unwrap();
    for _ in 0..3 {
        body.read_string().unwrap();
    }
    for _ in 0..3 {
        body.read_bool().unwrap();
    }
    (name, is_in, is_in_room, heading, body.read_i16().unwrap())
}

/// Who of the friends is somewhere else now.
async fn seen(client: &mut Client) -> (i32, bool, bool) {
    let (_, friends) = news(client).await;
    let [(0, who, is_in, is_in_room, _, _)] = friends[..] else {
        panic!("{friends:?}");
    };
    (who, is_in, is_in_room)
}

pub(crate) fn numbers(body: &[u8]) -> Vec<i32> {
    let mut body = PacketReader::new(body);
    std::iter::from_fn(|| body.read_i32().ok()).collect()
}

#[tokio::test]
async fn friends_see_each_other_come_and_go() {
    let world = World::with(people(&[(1, &[2, 3]), (2, &[1])], nothing)).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    assert_eq!(seen(&mut one).await, (2, true, false));
    two.go_to(1).await;
    assert_eq!(seen(&mut one).await, (2, true, true));
    two.go_to(2).await;
    assert_eq!(seen(&mut one).await, (2, true, false));
    assert_eq!(seen(&mut one).await, (2, true, true));
    drop(two);
    // They leave the room first.
    assert_eq!(seen(&mut one).await, (2, true, false));
    assert_eq!(seen(&mut one).await, (2, false, false));
}

#[tokio::test]
async fn whoever_does_not_want_it_known_is_never_there() {
    let hides = |account: &mut Account| {
        account.preferences.privacy.hides_online = account.id == 2;
    };
    let world = World::with(people(&[(1, &[2]), (2, &[1])], hides)).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    assert_eq!(seen(&mut one).await, (2, false, false));
    two.go_to(1).await;
    assert_eq!(seen(&mut one).await, (2, false, false));
    about(&mut one, 3997, &[]).await;
    one.say(3997, |body| body.write_i32(2)).await;
    assert_eq!(number(&one.until(CANNOT_FOLLOW).await), 0);
    assert_eq!(number(&one.until(CANNOT_FOLLOW).await), 1);
}

#[tokio::test]
async fn the_list_is_told_when_it_is_opened() {
    let staff = |account: &mut Account| {
        account.friends.most = 7;
        account.rank.most_friends = 400;
        grant(account, "acc_staff_chat");
    };
    let world = World::with(people(&[(1, &[2, 3])], staff)).await;
    let mut one = world.log_in(1).await;
    let _two = world.log_in(2).await;
    one.say(2781, |_| {}).await;
    assert_eq!(numbers(&one.until(LIMITS).await), [400, 400, 1100, 0]);
    let body = one.until(FRIENDS).await;
    let mut body = PacketReader::new(&body);
    let start = [(); 3].map(|()| body.read_i32().unwrap());
    assert_eq!(start, [1, 0, 3]);
    let mut listed = Vec::new();
    for _ in 0..3 {
        let id = body.read_i32().unwrap();
        let (name, is_in, ..) = friend(&mut body);
        listed.push((id, name, is_in));
    }
    let expected = [
        (-1, "Staff Chat", true),
        (2, "user-2", true),
        (3, "user-3", false),
    ];
    assert_eq!(
        listed,
        expected.map(|(id, name, is)| (id, name.to_owned(), is))
    );
    one.say(1419, |_| {}).await;
    assert_eq!(news(&mut one).await.1.len(), 3);
}

#[tokio::test]
async fn two_become_friends_once_the_other_says_yes() {
    let world = World::with(people(&[], nothing)).await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    ask(&mut one, " USER-2 ").await;
    assert_eq!(number(&two.until(ASKS).await), 1);
    two.say(2448, |_| {}).await;
    assert_eq!(numbers(&two.until(ASKERS).await)[..3], [1, 1, 1]);

    // Nobody says yes to themselves.
    about(&mut one, 137, &[2]).await;
    assert_eq!(one.so_far().await, [0; 0]);
    about(&mut two, 137, &[1]).await;
    assert_eq!(news(&mut two).await.1, [(1, 1, true, false, 0, 0)]);
    assert_eq!(news(&mut one).await.1, [(1, 2, true, false, 0, 0)]);
    assert_eq!(world.change(|tables| tables.friends.clone()), [(1, 2)]);

    about(&mut one, 1689, &[2, 2, 9, -1]).await;
    assert_eq!(news(&mut two).await.1, [(-1, 1, false, false, 0, 0)]);
    assert_eq!(news(&mut one).await.1, [(-1, 2, false, false, 0, 0)]);
    drop(two);
    one.so_far().await;
    assert_eq!(world.change(|tables| tables.friends.len()), 0);
}

#[tokio::test]
async fn two_who_ask_each_other_are_friends() {
    let world = World::with(people(&[], nothing)).await;
    let mut one = world.log_in(1).await;
    // The other need not be there.
    world.change(|tables| {
        tables.requests.push((1, 5));
        let them = Prospect {
            blocks_requests: true,
            rank: 1,
            most: 300,
            ..Prospect::default()
        };
        tables.prospects.insert(5, them);
        tables.prospects.insert(6, them);
    });
    ask(&mut one, "user-5").await;
    assert_eq!(news(&mut one).await.1, [(1, 5, false, false, 0, 0)]);
    pause().await;
    ask(&mut one, "user-6").await;
    assert_eq!(numbers(&one.until(OBSTACLE).await), [0, 3]);
    pause().await;
    ask(&mut one, "nobody").await;
    assert_eq!(numbers(&one.until(OBSTACLE).await), [0, 4]);
}

async fn pause() {
    tokio::time::sleep(std::time::Duration::from_millis(550)).await;
}

#[tokio::test]
async fn whoever_there_is_no_place_for_goes_on_waiting() {
    let few = |account: &mut Account| account.friends.most = 2;
    let world = World::with(|tables| {
        people(&[(1, &[2])], few)(tables);
        tables.requests = vec![(1, 4), (1, 5), (1, 6), (1, 200)];
        tables.prospects.insert(
            4,
            Prospect {
                rank: 1,
                friends: 3,
                most: 3,
                ..Prospect::default()
            },
        );
    })
    .await;
    let mut one = world.log_in(1).await;
    about(&mut one, 137, &[4, 200, 5, 6, 7]).await;
    assert_eq!(news(&mut one).await.1, [(1, 5, false, false, 0, 0)]);
    assert_eq!(numbers(&one.until(OBSTACLE).await), [0, 1]);
    assert_eq!(
        numbers(&one.until(OBSTACLES).await),
        [4, 4, 2, 200, 4, 6, 1, 7, 1]
    );
    assert_eq!(number(&one.until(ASKERS).await), 2);
    // And may be told no.
    one.say(2890, |body| {
        body.write_bool(false);
        body.write_i32(1);
        body.write_i32(4);
    })
    .await;
    one.say(2448, |_| {}).await;
    assert_eq!(number(&one.until(ASKERS).await), 1);
    one.say(2890, |body| body.write_bool(true)).await;
    one.say(2448, |_| {}).await;
    assert_eq!(number(&one.until(ASKERS).await), 0);
}

#[tokio::test]
async fn whoever_has_blocked_the_other_is_told_so() {
    let world = World::with(people(&[(1, &[]), (2, &[])], |account| {
        if account.id == 1 {
            account.chat.blocked.insert(2);
        }
    }))
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    ask(&mut one, "user-2").await;
    assert_eq!(numbers(&one.until(OBSTACLE).await), [0, 8]);
    ask(&mut two, "user-1").await;
    assert_eq!(numbers(&two.until(OBSTACLE).await), [0, 7]);
}

#[tokio::test]
async fn friends_are_kept_under_headings() {
    let world = World::with(people(&[(1, &[2, 3])], nothing)).await;
    let mut one = world.log_in(1).await;
    named(&mut one, 4081, " Work ").await;
    let heading = |id, name: &str| vec![(id, name.to_owned())];
    assert_eq!(news(&mut one).await, (heading(41, "Work"), Vec::new()));
    named(&mut one, 4081, "WORK").await;
    let put = |friend: i32, heading: i32| {
        move |body: &mut polaris_protocol::PacketWriter| {
            body.write_i32(friend);
            body.write_i32(heading);
        }
    };
    one.say(4084, put(2, 40)).await;
    one.say(4084, put(2, 41)).await;
    assert_eq!(news(&mut one).await.1, [(0, 2, false, false, 41, 0)]);
    one.say(3768, put(2, 4)).await;
    one.say(3768, put(9, 1)).await;
    one.say(3768, put(2, 3)).await;
    assert_eq!(news(&mut one).await.1, [(0, 2, false, false, 41, 3)]);
    one.say(4082, |body| {
        body.write_i32(41);
        body.write_string("work").unwrap();
    })
    .await;
    assert_eq!(news(&mut one).await, (heading(41, "work"), Vec::new()));
    one.say(4083, |body| body.write_i32(41)).await;
    assert_eq!(
        news(&mut one).await,
        (Vec::new(), vec![(0, 2, false, false, 0, 3)])
    );
    one.say(2448, |_| {}).await;
    one.until(ASKERS).await;
    assert_eq!(
        world.change(|tables| tables.friend_book.clone()),
        [
            "1: new Work",
            "1: 2 under 41",
            "1: 2 is 3",
            "1: 41 says work",
            "1: no 41"
        ]
    );
}

#[tokio::test]
async fn a_friend_is_followed_to_where_they_are() {
    let world = World::with(|tables| {
        let change = |account: &mut Account| {
            account.preferences.privacy.blocks_following = account.id == 2;
            match account.id {
                3 => grant(account, "acc_can_stalk"),
                4 => grant(account, "acc_supporttool"),
                _ => {}
            }
        };
        people(&[(1, &[2, 5]), (2, &[]), (3, &[2]), (4, &[])], change)(tables);
        let text = "%user% is right here".to_owned();
        tables
            .texts
            .insert("stalk.failed.same.room".to_owned(), text);
    })
    .await;
    let follow = async |client: &mut Client, user: i32| {
        client.say(3997, |body| body.write_i32(user)).await;
    };
    let mut two = world.log_in(2).await;
    let mut one = world.log_in(1).await;
    follow(&mut one, 3).await;
    assert_eq!(number(&one.until(CANNOT_FOLLOW).await), 0);
    follow(&mut one, 5).await;
    assert_eq!(number(&one.until(CANNOT_FOLLOW).await), 1);
    follow(&mut one, 2).await;
    assert_eq!(number(&one.until(CANNOT_FOLLOW).await), 3);
    let mut three = world.log_in(3).await;
    follow(&mut three, 2).await;
    assert_eq!(number(&three.until(CANNOT_FOLLOW).await), 2);
    two.go_to(1).await;
    follow(&mut three, 2).await;
    assert_eq!(number(&three.until(FORWARD).await), 1);
    let mut four = world.log_in(4).await;
    follow(&mut four, 2).await;
    assert_eq!(number(&four.until(FORWARD).await), 1);
    three.go_to(1).await;
    three.so_far().await;
    follow(&mut three, 2).await;
    crate::people::told(&mut three, "user-2 is right here").await;
}

#[tokio::test]
async fn people_are_found_by_the_beginning_of_their_names() {
    let house = House {
        friends: FriendCare {
            results: 3,
            ..World::house().friends
        },
        ..World::house()
    };
    let world = World::open(house, people(&[(1, &[2, 12])], nothing)).await;
    let mut one = world.log_in(1).await;
    let _two = world.log_in(2).await;
    let found = async |client: &mut Client, name: &str| {
        named(client, 1210, name).await;
        let body = client.until(FOUND).await;
        let mut body = PacketReader::new(&body);
        let mut groups = [Vec::new(), Vec::new()];
        for group in &mut groups {
            for _ in 0..body.read_i32().unwrap() {
                let id = body.read_i32().unwrap();
                body.read_string().unwrap();
                body.read_string().unwrap();
                let (is_in, can) = (body.read_bool().unwrap(), body.read_bool().unwrap());
                body.read_string().unwrap();
                body.read_i32().unwrap();
                body.read_string().unwrap();
                body.read_string().unwrap();
                group.push((id, is_in, can));
            }
        }
        groups
    };
    let friends = vec![(2, true, true), (12, false, false)];
    let all = [friends, vec![(1, true, false), (3, false, false)]];
    assert_eq!(found(&mut one, " US er-").await, all);
    pause().await;
    // Another search has to wait, unless the hotel knows the answer.
    named(&mut one, 1210, "nobody").await;
    pause().await;
    assert_eq!(found(&mut one, "user-").await, all);
    assert_eq!(
        world.change(|tables| tables.friend_book.clone()),
        ["looked for user-"]
    );
}

#[tokio::test]
async fn whoever_wants_to_meet_people_is_sent_where_there_are_some() {
    let world = World::with(|tables| {
        people(&[], nothing)(tables);
        tables.rooms.get_mut(&2).unwrap().is_public = true;
    })
    .await;
    let mut one = world.log_in(1).await;
    one.say(516, |_| {}).await;
    assert_eq!(one.until(MEETING_PLACE).await[..], [0]);
    let mut two = world.log_in(2).await;
    two.go_to(2).await;
    one.say(516, |_| {}).await;
    assert_eq!(one.until(MEETING_PLACE).await[..], [1]);
    assert_eq!(number(&one.until(FORWARD).await), 2);
}

#[tokio::test]
async fn a_new_friend_counts_for_both() {
    let world = World::with(|tables| {
        people(&[(1, &[3]), (2, &[3, 4])], nothing)(tables);
        count(tables, &["FriendListSize"]);
        for (user, friends) in [(1, 1), (2, 2)] {
            let known = (user, "FriendListSize".to_owned());
            tables.achieved.progress.insert(known, friends);
        }
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    ask(&mut one, "user-2").await;
    two.until(ASKS).await;
    about(&mut two, 137, &[1]).await;
    let far = |tables: &Tables| [1, 2].map(|user| tables.achieved.of(user, "FriendListSize"));
    world.keeps(far, [2, 3]).await;
}
