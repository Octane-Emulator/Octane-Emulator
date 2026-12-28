//! What people get further with by what they do.

use polaris_protocol::PacketReader;
use polaris_server::House;
use polaris_server::achievement::{Achievement, Level};
use polaris_server::purse::Currency;
use polaris_server::sample;
use polaris_server::talent::StoredLevel;

use crate::memory::Tables;
use crate::people::{grant, now, rooms, talk, told, with};
use crate::world::{Client, World};

const ALL: u16 = 305;
const REACHED: u16 = 806;
const FRIEND_ACHIEVES: u16 = 3082;
const FURTHER: u16 = 2107;
const LEVELS: u16 = 2501;
const NEW_BADGE: u16 = 2493;
const POINTS: u16 = 1968;
const REWARDED: u16 = 638;
const TALENT: u16 = 1203;
const NEW_THINGS: u16 = 2103;
const FREE_CLUB: u16 = 2764;
const OUT_OF_DATE: u16 = 3151;
const TRACK: u16 = 3406;

/// Something to achieve, with a level for each of these: how far one has to be, and how many duckets there are for it.
pub(crate) fn achievement(id: i32, name: &str, levels: &[(i32, i32)]) -> Achievement {
    let levels = (1..).zip(levels).map(|(level, &(needed, reward))| Level {
        level,
        reward,
        currency: Currency::DUCKETS,
        points: 5,
        needed,
    });
    Achievement {
        id,
        name: name.to_owned(),
        category: "explore".to_owned(),
        subcategory: "lost".to_owned(),
        state: 1,
        display: 2,
        levels: levels.map(|level| (level.level, level)).collect(),
    }
}

/// Has the hotel count these, of which nobody ever gets to a level.
pub(crate) fn count(tables: &mut Tables, names: &[&str]) {
    let counted = (100..).zip(names);
    let counted = counted.map(|(id, name)| achievement(id, name, &[(10_000, 0)]));
    tables.achieved.achievements.extend(counted);
}

fn days(tables: &mut Tables) {
    rooms(tables);
    tables.achieved.achievements = vec![
        achievement(7, "Login", &[(2, 10), (4, 20)]),
        achievement(3, "RegistrationDuration", &[(100, 0)]),
    ];
}

/// Somebody was here yesterday, and had come so many days in a row by then.
fn was_here_yesterday(tables: &mut Tables, user: i32, days_in_a_row: i32) {
    with(tables, user, |account| {
        account.joined = now();
        account.last_here = now() - 86_400;
        account.progress.days_in_a_row = days_in_a_row;
    });
}

/// How far somebody is as they are told, and the level that is next.
async fn further(client: &mut Client) -> (i32, String, i32) {
    let body = client.until(FURTHER).await;
    let mut body = PacketReader::new(&body);
    let id = body.read_i32().unwrap();
    body.read_i32().unwrap();
    let badge = body.read_string().unwrap().into_owned();
    for _ in 0..4 {
        body.read_i32().unwrap();
    }
    (id, badge, body.read_i32().unwrap())
}

#[tokio::test]
async fn whoever_comes_another_day_gets_to_a_level_and_is_paid_for_it() {
    let world = World::with(|tables| {
        days(tables);
        was_here_yesterday(tables, 1, 1);
    })
    .await;
    let mut one = world.let_in(1).await;
    let levels = one.until(LEVELS).await;
    let mut levels = PacketReader::new(&levels);
    assert_eq!(levels.read_i32().unwrap(), 2);
    assert_eq!(levels.read_string().unwrap(), "RegistrationDuration");

    one.until(NEW_BADGE).await;
    let points = one.until(POINTS).await;
    assert_eq!(points, 5_i32.to_be_bytes());
    let reached = one.until(REACHED).await;
    let mut reached = PacketReader::new(&reached);
    let mut number = || reached.read_i32().unwrap();
    assert_eq!([number(), number(), number()], [7, 1, 1007]);
    assert_eq!(reached.read_string().unwrap(), "ACH_Login1");
    assert_eq!(further(&mut one).await, (7, "ACH_Login2".to_owned(), 2));
    world.keeps(|tables| tables.has(1, 0), 10).await;
    let days = |tables: &Tables| tables.achieved.days.get(&1).copied();
    world.keeps(days, Some(2)).await;
}

#[tokio::test]
async fn somebody_can_look_up_how_far_they_are() {
    let world = World::with(|tables| {
        days(tables);
        was_here_yesterday(tables, 1, 0);
        with(tables, 1, |account| account.last_here = now() - 10 * 86_400);
        tables.achieved.progress.insert((1, "Login".to_owned()), 4);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.say(219, |_| {}).await;
    let all = one.until(ALL).await;
    let mut all = PacketReader::new(&all);
    assert_eq!(all.read_i32().unwrap(), 2);
    let mut read = || {
        let numbers: Vec<i32> = (0..2).map(|_| all.read_i32().unwrap()).collect();
        let badge = all.read_string().unwrap().into_owned();
        let more: Vec<i32> = (0..5).map(|_| all.read_i32().unwrap()).collect();
        let is_done = all.read_bool().unwrap();
        let under = [(); 2].map(|()| all.read_string().unwrap().into_owned());
        let last = [(); 2].map(|()| all.read_i32().unwrap());
        (numbers, badge, more, is_done, under, last)
    };
    let under = ["explore".to_owned(), "lost".to_owned()];
    let days = "ACH_RegistrationDuration1".to_owned();
    let nothing = (
        vec![3, 1],
        days,
        vec![0, 100, 0, 0, 0],
        false,
        under.clone(),
        [1, 2],
    );
    assert_eq!(read(), nothing);
    let done = (
        vec![7, 2],
        "ACH_Login2".to_owned(),
        vec![4, 4, 0, 0, 4],
        true,
        under,
        [2, 2],
    );
    assert_eq!(read(), done);
    assert_eq!(all.read_string().unwrap(), "");
    assert_eq!(all.read_i32().unwrap(), 2);
}

#[tokio::test]
async fn what_was_done_for_somebody_who_was_away_counts_when_they_come() {
    let world = World::with(|tables| {
        days(tables);
        tables.achieved.achievements = vec![
            achievement(9, "NotesReceived", &[(3, 7)]),
            Achievement {
                state: 0,
                ..achievement(10, "Closed", &[(1, 7)])
            },
        ];
        tables.achieved.waiting = [((1, 9), 3), ((1, 10), 1)].into();
    })
    .await;
    let mut one = world.log_in(1).await;
    assert_eq!(
        further(&mut one).await,
        (9, "ACH_NotesReceived1".to_owned(), 3)
    );
    let left = [((1, 10), 1)].into();
    world
        .keeps(|tables| tables.achieved.waiting.clone(), left)
        .await;
}

#[tokio::test]
async fn friends_and_the_room_hear_of_what_somebody_achieves() {
    let world = World::with(|tables| {
        days(tables);
        was_here_yesterday(tables, 1, 1);
        for (user, friend) in [(1, 2), (2, 1), (1, 3), (3, 1)] {
            with(tables, user, |account| {
                let friend = polaris_server::friend::Friend::new(&sample::account(friend));
                account.friends.friends.insert(friend.id, friend);
            });
        }
        with(tables, 3, |account| account.chat.ignored.push(1));
    })
    .await;
    let mut two = world.log_in(2).await;
    let mut three = world.log_in(3).await;
    let mut one = world.log_in(1).await;
    let told = two.until(FRIEND_ACHIEVES).await;
    let mut told = PacketReader::new(&told);
    assert_eq!(told.read_string().unwrap(), "1");
    assert_eq!(told.read_i32().unwrap(), 1);
    assert_eq!(told.read_string().unwrap(), "ACH_Login1");
    further(&mut one).await;
    // Whoever does not want to hear from them hears nothing of this either.
    three.say(219, |_| {}).await;
    loop {
        let (header, _) = three.next().await.unwrap();
        assert_ne!(header, FRIEND_ACHIEVES);
        if header == ALL {
            break;
        }
    }
}

#[tokio::test]
async fn staff_can_have_it_read_again() {
    let world = World::with(|tables| {
        days(tables);
        with(tables, 1, |account| {
            grant(account, "cmd_update_achievements");
        });
        let done = "commands.succes.cmd_update_achievements.updated".to_owned();
        tables.texts.insert(done, "Done!".to_owned());
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    world.change(|tables| tables.achieved.achievements.truncate(1));
    talk(&mut one, ":uach").await;
    told(&mut one, "Done!").await;
    one.say(219, |_| {}).await;
    let all = one.until(ALL).await;
    assert_eq!(PacketReader::new(&all).read_i32().unwrap(), 1);
}

/// Says that somebody has done this in their client.
pub(crate) async fn did(client: &mut Client, what: [&str; 3]) {
    client
        .say(3457, |body| {
            for word in what {
                body.write_string(word).unwrap();
            }
        })
        .await;
}

#[tokio::test]
async fn what_somebody_has_seen_in_their_client_counts_once() {
    let names = ["SafetyQuizGraduate", "SelfModForumCanReadSeen"];
    let world = World::with(|tables| {
        rooms(tables);
        count(tables, &names);
    })
    .await;
    let mut one = world.log_in(1).await;
    for what in [
        ["Quiz", "7", ""],
        ["", "", "forum.can.read.seen"],
        ["", "", "forum.can.read.seen"],
        ["Quiz", "8", "something.else"],
    ] {
        did(&mut one, what).await;
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    }
    let far = |tables: &Tables| names.map(|name| tables.achieved.of(1, name));
    world.keeps(far, [1, 1]).await;
}

#[tokio::test]
async fn a_room_of_somebody_else_counts_the_first_time() {
    let world = World::with(|tables| {
        rooms(tables);
        count(tables, &["RoomEntry", "RoomDecoFurniCount"]);
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut two = world.log_in(2).await;
    for room in [1, 2, 1, 2] {
        one.go_to(room).await;
        two.go_to(room).await;
    }
    let been = |tables: &Tables| [1, 2].map(|user| tables.achieved.of(user, "RoomEntry"));
    world.keeps(been, [1, 2]).await;
}

#[tokio::test]
async fn coming_in_counts_friends_and_months_in_the_club() {
    let world = World::with(|tables| {
        rooms(tables);
        count(tables, &["FriendListSize", "VipHC"]);
        for user in [1, 2] {
            with(tables, user, |account| {
                for friend in 3..=6 {
                    let friend = polaris_server::friend::Friend::new(&sample::account(friend));
                    account.friends.friends.insert(friend.id, friend);
                }
                account.club.before = 40 * 86_400;
            });
        }
        let friends = (2, "FriendListSize".to_owned());
        tables.achieved.progress.insert(friends, 2);
    })
    .await;
    let _one = world.log_in(1).await;
    let _two = world.log_in(2).await;
    let far = |tables: &Tables| {
        [1, 2].map(|user| {
            let of = |name| tables.achieved.of(user, name);
            [of("FriendListSize"), of("VipHC")]
        })
    };
    // The first time it only counts that somebody has friends at all, or might.
    world.keeps(far, [[1, 2], [4, 2]]).await;
}

fn level(level: i32, tasks: (&str, &str)) -> StoredLevel {
    StoredLevel {
        track: "citizenship".to_owned(),
        level,
        achievements: tasks.0.to_owned(),
        levels: tasks.1.to_owned(),
        ..StoredLevel::default()
    }
}

/// A hotel where people become citizens: at once, by what they see, and by what there is no way to.
async fn with_citizens(change: impl FnOnce(&mut Tables)) -> World {
    let house = House {
        has_talents: true,
        ..World::house()
    };
    World::open(house, |tables| {
        rooms(tables);
        tables.catalogue = vec![sample::article(1)];
        tables.achieved.achievements = vec![achievement(5, "SafetyQuizGraduate", &[(1, 0)])];
        tables.achieved.talents = vec![
            level(0, ("", "")),
            StoredLevel {
                furniture: "1".to_owned(),
                perks: "TRADE".to_owned(),
                badges: "CITIZEN".to_owned(),
                club_days: 7,
                ..level(1, ("ACH_SafetyQuizGraduate", "1"))
            },
            level(2, ("999", "1")),
        ];
        change(tables);
    })
    .await
}

/// Which track, at which level somebody is, and which is the highest.
async fn standing(client: &mut Client) -> (String, i32, i32) {
    let body = client.until(TALENT).await;
    let mut body = PacketReader::new(&body);
    let track = body.read_string().unwrap().into_owned();
    (track, body.read_i32().unwrap(), body.read_i32().unwrap())
}

#[tokio::test]
async fn somebody_becomes_a_citizen_by_what_they_achieve() {
    let world = with_citizens(|_| {}).await;
    let mut one = world.let_in(1).await;
    one.until(LEVELS).await;
    // As they come in, and once they are at the level that asks nothing.
    for right in [
        ("citizenship", -1, 2),
        ("helper", -1, 4),
        ("citizenship", 0, 2),
    ] {
        let (track, at, highest) = standing(&mut one).await;
        assert_eq!((track.as_str(), at, highest), right);
    }

    did(&mut one, ["Quiz", "7", ""]).await;
    for header in [NEW_THINGS, OUT_OF_DATE, NEW_BADGE, REWARDED] {
        one.until(header).await;
    }
    assert_eq!(standing(&mut one).await.1, 1);
    one.until(FREE_CLUB).await;
    world.change(|tables| {
        assert_eq!(tables.achieved.standing[&(1, "citizenship")], 1);
        assert_eq!(tables.furniture.len(), 1);
        assert_eq!(tables.badges, [(1, "CITIZEN".to_owned())]);
        let week = now() + 7 * 86_400;
        assert!((tables.memberships[&1].until - week).abs() < 5);
    });
}

#[tokio::test]
async fn a_client_shows_a_track_with_how_far_somebody_is() {
    let world = with_citizens(|_| {}).await;
    let mut one = world.log_in(1).await;
    standing(&mut one).await;
    one.say(196, |body| body.write_string(" Citizenship").unwrap())
        .await;
    let track = one.until(TRACK).await;
    let mut track = PacketReader::new(&track);
    assert_eq!(track.read_string().unwrap(), "citizenship");
    assert_eq!(track.read_i32().unwrap(), 3);
    let first: Vec<i32> = (0..5).map(|_| track.read_i32().unwrap()).collect();
    assert_eq!(first, [0, 2, 0, -1, -1], "it is behind them");
    let next: Vec<i32> = (0..5).map(|_| track.read_i32().unwrap()).collect();
    assert_eq!(next, [1, 1, 1, 5, 1], "it is being worked at");

    one.say(2127, |body| body.write_string("HELPER").unwrap())
        .await;
    loop {
        let (track, at, _) = standing(&mut one).await;
        if track == "helper" && at == -1 {
            break;
        }
    }
    one.say(2127, |body| body.write_string("king").unwrap())
        .await;
    assert!(!one.so_far().await.contains(&TALENT));
}

#[tokio::test]
async fn nobody_becomes_anything_in_a_hotel_without_talents() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.achieved.talents = vec![level(0, ("", ""))];
    })
    .await;
    let mut one = world.log_in(1).await;
    one.say(196, |body| body.write_string("citizenship").unwrap())
        .await;
    let heard = one.so_far().await;
    assert!(!heard.contains(&TRACK) && !heard.contains(&TALENT));
    world.change(|tables| assert_eq!(tables.achieved.standing.len(), 0));
}
