//! Reward tracks over a connection: earning points, taking prizes, paying for more, and changing them.

use polaris_game::Goal;
use polaris_protocol::PacketReader;
use polaris_server::prize::Reward;
use polaris_server::purse::{Currency, Purse};
use polaris_server::track::{Level, Premium, Prize, Task, Track};

use crate::memory::Tables;
use crate::people::{grant, now, rooms, talk, with};
use crate::tasks::reward;
use crate::world::{Client, World};

const UPGRADED: u16 = 2248;
const LIST: u16 = 2327;
const CLAIMED: u16 = 9451;
const MOVED: u16 = 9452;
const RECORDS: u16 = 10100;
const EDITED: u16 = 10105;
const FOUND: u16 = 10107;
const TEXTS: u16 = 10109;
const WHISPER: u16 = 2704;

fn task(id: &str, goal: Goal, levels: &[(i32, i32, bool)]) -> Task {
    let levels = levels.iter().map(|&(needed, points, is_premium)| Level {
        needed,
        points,
        is_premium,
    });
    Task {
        id: id.to_owned(),
        action: goal.action().to_owned(),
        goal: Some(goal),
        levels: levels.collect(),
        ..Task::default()
    }
}

fn prize(id: &str, needed: i32, is_premium: bool, reward: Reward) -> Prize {
    Prize {
        id: id.to_owned(),
        needed,
        is_premium,
        reward,
        ..Prize::default()
    }
}

/// A track on which it counts to visit rooms, with a prize for anybody and one for those who pay.
pub(crate) fn track(id: &str) -> Track {
    Track {
        id: id.to_owned(),
        theme: "blue".to_owned(),
        has_premium: true,
        premium: Premium {
            boost: 2.0,
            at_once: 5,
            diamonds: 0,
            credits: 30,
        },
        is_on: true,
        tasks: vec![task(
            "visit",
            Goal::VisitRoom,
            &[(1, 10, false), (1, 3, true), (3, 10, false)],
        )],
        prizes: vec![
            prize("small", 10, false, reward("duckets", "", 7)),
            prize("large", 20, true, reward("badge", "WALKER", 1)),
        ],
        texts: [("name".to_owned(), "Walks".to_owned())].into(),
        ..Track::default()
    }
}

/// The tracks a client is shown, with the points on each, whether that is because something has changed, and how many are
/// only there for what is left to take.
async fn shown(client: &mut Client) -> (Vec<(String, i32)>, bool, i32) {
    let body = client.until(LIST).await;
    let mut body = PacketReader::new(&body);
    body.read_bool().unwrap();
    let mut tracks = Vec::new();
    for _ in 0..body.read_i32().unwrap() {
        let id = body.read_string().unwrap().into_owned();
        body.read_string().unwrap();
        tracks.push((id, body.read_i32().unwrap()));
        if body.read_bool().unwrap() {
            // How many times as many points there are is twice as long as a number.
            for _ in 0..5 {
                body.read_i32().unwrap();
            }
        }
        for _ in 0..3 {
            body.read_bool().unwrap();
        }
        for _ in 0..body.read_i32().unwrap() {
            for _ in 0..3 {
                body.read_string().unwrap();
            }
            body.read_i32().unwrap();
            body.read_bool().unwrap();
            for _ in 0..body.read_i32().unwrap() {
                body.read_i32().unwrap();
                body.read_i32().unwrap();
                body.read_bool().unwrap();
            }
        }
        for _ in 0..body.read_i32().unwrap() {
            body.read_string().unwrap();
            body.read_i32().unwrap();
            body.read_i16().unwrap();
            body.read_string().unwrap();
            body.read_string().unwrap();
            body.read_i32().unwrap();
            for _ in 0..3 {
                body.read_bool().unwrap();
            }
        }
    }
    (tracks, body.read_bool().unwrap(), body.read_i32().unwrap())
}

/// How often somebody has done what, and how many points they have.
pub(crate) async fn moved(client: &mut Client) -> (String, i32, i32) {
    let body = client.until(MOVED).await;
    let mut body = PacketReader::new(&body);
    body.read_string().unwrap();
    (
        body.read_string().unwrap().into_owned(),
        body.read_i32().unwrap(),
        body.read_i32().unwrap(),
    )
}

/// What comes of wanting a prize.
async fn claim(client: &mut Client, track: &str, prize: &str) -> i32 {
    client
        .say(1111, |body| {
            body.write_string(track).unwrap();
            body.write_string(prize).unwrap();
        })
        .await;
    let body = client.until(CLAIMED).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_string().unwrap(), track);
    assert_eq!(body.read_string().unwrap(), prize);
    body.read_i32().unwrap()
}

/// What comes of wanting more, and how many points somebody has then.
async fn upgrade(client: &mut Client, track: &str) -> (i32, i32) {
    client
        .say(3022, |body| body.write_string(track).unwrap())
        .await;
    let body = client.until(UPGRADED).await;
    let mut body = PacketReader::new(&body);
    assert_eq!(body.read_string().unwrap(), track);
    (body.read_i32().unwrap(), body.read_i32().unwrap())
}

#[tokio::test]
async fn what_people_do_earns_points_and_those_are_good_for_prizes() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.tracks.all = vec![track("walks")];
    })
    .await;
    let mut one = world.let_in(1).await;
    let texts = one.until(TEXTS).await;
    let mut texts = PacketReader::new(&texts);
    assert_eq!(texts.read_i32().unwrap(), 1);
    assert_eq!(texts.read_string().unwrap(), "reward_track.walks.name");
    let walks = |points| vec![("walks".to_owned(), points)];
    assert_eq!(shown(&mut one).await, (walks(0), false, 0));
    one.until(1937).await;

    assert_eq!(claim(&mut one, "walks", "small").await, 5);
    one.go_to(2).await;
    assert_eq!(moved(&mut one).await, ("visit".to_owned(), 1, 10));
    assert_eq!(claim(&mut one, "walks", "small").await, 0);
    world.keeps(|tables| tables.has(1, 0), 7).await;
    assert_eq!(claim(&mut one, "walks", "small").await, 6);
    assert_eq!(claim(&mut one, "walks", "large").await, 8);
    assert_eq!(claim(&mut one, "walks", "other").await, 3);
    assert_eq!(claim(&mut one, "other", "small").await, 2);
    let kept = |tables: &mut Tables| tables.tracks.points[&(1, "walks".to_owned())];
    assert_eq!(world.change(kept), (10, false));
}

#[tokio::test]
async fn whoever_pays_catches_up_and_earns_more() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.tracks.all = vec![
            track("walks"),
            Track {
                has_premium: false,
                ..track("plain")
            },
        ];
        with(tables, 1, |account| {
            account.purse = Purse::new([(Currency::CREDITS, 29)]);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(2).await;
    assert_eq!(moved(&mut one).await.2, 10);
    assert_eq!(upgrade(&mut one, "plain").await, (4, 0));
    assert_eq!(upgrade(&mut one, "walks").await, (7, 10));
    drop(one);

    let world = World::with(|tables| {
        rooms(tables);
        tables.tracks.all = vec![track("walks")];
        with(tables, 1, |account| {
            account.journeys.on_mut("walks").points = 1;
            account.purse = Purse::new([(Currency::CREDITS, 100)]);
        });
        tables.money.insert((1, -1), 100);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(2).await;
    assert_eq!(moved(&mut one).await.2, 11);
    // Five at once, and twice the three they have missed.
    assert_eq!(upgrade(&mut one, "walks").await, (0, 22));
    assert_eq!(shown(&mut one).await.0[0].1, 22);
    world.keeps(|tables| tables.has(1, -1), 70).await;
    assert_eq!(upgrade(&mut one, "walks").await, (5, 22));
    assert_eq!(claim(&mut one, "walks", "large").await, 0);
    // It does not count to be at home. The third time is worth twice ten.
    for (times, points) in [(2, 22), (3, 42)] {
        one.go_to(1).await;
        one.go_to(2).await;
        assert_eq!(moved(&mut one).await, ("visit".to_owned(), times, points));
    }
}

#[tokio::test]
async fn a_track_that_is_over_is_only_shown_to_those_who_can_still_take_something() {
    let over = |ago| Track {
        ends_at: now() - ago,
        ..track("walks")
    };
    for (ago, points, sees, claims) in [
        (86_400, 10, 1, 0),
        (86_400, 9, 0, 5),
        (8 * 86_400, 10, 0, 2),
    ] {
        let world = World::with(|tables| {
            rooms(tables);
            tables.tracks.all = vec![over(ago)];
            with(tables, 1, |account| {
                account.journeys.on_mut("walks").points = points;
            });
        })
        .await;
        let mut one = world.let_in(1).await;
        let (tracks, _, left) = shown(&mut one).await;
        assert_eq!((tracks.len(), left), (usize::from(sees == 1), sees));
        one.until(1937).await;
        assert_eq!(upgrade(&mut one, "walks").await, (2, 0));
        assert_eq!(claim(&mut one, "walks", "small").await, claims);
    }
}

#[tokio::test]
async fn whoever_cannot_be_given_a_prize_can_take_it_later() {
    let world = World::with(|tables| {
        rooms(tables);
        let mut walks = track("walks");
        walks.prizes = vec![
            prize("much", 0, false, reward("duckets", "", 7)),
            prize("gone", 0, false, reward("furni", "no_such_chair", 1)),
            prize("none", 0, false, reward("gold", "", 1)),
        ];
        tables.tracks.all = vec![walks];
        tables.money.insert((1, 0), i32::MAX);
    })
    .await;
    let mut one = world.log_in(1).await;
    for _ in 0..2 {
        assert_eq!(claim(&mut one, "walks", "much").await, 7);
        assert_eq!(claim(&mut one, "walks", "gone").await, 7);
        one.breathe().await;
    }
    assert_eq!(claim(&mut one, "walks", "none").await, 0);
}

/// What came of a change: whether it was made, and what was wrong.
async fn edited(client: &mut Client) -> (bool, String) {
    let body = client.until(EDITED).await;
    let mut body = PacketReader::new(&body);
    let is_done = body.read_bool().unwrap();
    (is_done, body.read_string().unwrap().into_owned())
}

#[tokio::test]
async fn staff_change_tracks_while_people_are_on_them() {
    let world = World::with(|tables| {
        rooms(tables);
        with(tables, 1, |account| grant(account, "acc_rewardtrack"));
    })
    .await;
    let mut two = world.log_in(2).await;
    let mut one = world.log_in(1).await;
    two.say(10100, |_| {}).await;
    assert_eq!(edited(&mut two).await, (false, "No permission".to_owned()));

    let save = |id: &'static str| {
        move |body: &mut polaris_protocol::PacketWriter| {
            body.write_string(id).unwrap();
            body.write_string(" red ").unwrap();
            for _ in 0..3 {
                body.write_i32(0);
            }
            body.write_bool(true);
            for number in [150, 1, 2, 3] {
                body.write_i32(number);
            }
            body.write_bool(true);
        }
    };
    one.say(10101, save("sum mer")).await;
    let wrong = "The track id may only use letters, digits, '_', '-' and '.'";
    assert_eq!(edited(&mut one).await, (false, wrong.to_owned()));
    tokio::time::sleep(std::time::Duration::from_millis(550)).await;
    one.say(10101, save("summer")).await;
    one.until(RECORDS).await;
    assert_eq!(edited(&mut one).await, (true, String::new()));
    let summer = vec![("summer".to_owned(), 0)];
    assert_eq!(shown(&mut two).await, (summer, true, 0));

    one.say(10103, |body| {
        body.write_string("summer").unwrap();
        body.write_string("chair").unwrap();
        body.write_i32(1);
        body.write_i32(0);
        body.write_string("furni").unwrap();
        body.write_string("no_such_chair").unwrap();
        body.write_i32(1);
        body.write_bool(false);
        body.write_i32(0);
    })
    .await;
    let wrong = "No furni is named no_such_chair (items_base.item_name)";
    assert_eq!(edited(&mut one).await, (false, wrong.to_owned()));

    one.say(10102, |body| {
        for word in ["summer", "talk", "TALK_IN_ROOM", ""] {
            body.write_string(word).unwrap();
        }
        body.write_bool(false);
        body.write_i32(0);
        body.write_i32(1);
        body.write_i32(1);
        body.write_i32(9);
        body.write_bool(false);
    })
    .await;
    assert!(edited(&mut one).await.0);
    one.go_to(1).await;
    two.go_to(1).await;
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    talk(&mut two, "hello").await;
    assert_eq!(moved(&mut two).await, ("talk".to_owned(), 1, 9));

    one.say(10104, |body| {
        for word in ["track", "summer", ""] {
            body.write_string(word).unwrap();
        }
    })
    .await;
    assert!(edited(&mut one).await.0);
    loop {
        let (tracks, ..) = shown(&mut two).await;
        if tracks.is_empty() {
            break;
        }
    }
    one.say(10106, |body| body.write_string("").unwrap()).await;
    let found = one.until(FOUND).await;
    assert_eq!(found, [0, 0, 0, 0, 0, 0]);
}

#[tokio::test]
async fn staff_give_points_and_read_the_tracks_again() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.tracks.all = vec![track("walks")];
        with(tables, 1, |account| {
            grant(account, "cmd_reward_points");
            grant(account, "cmd_update_reward_tracks");
        });
    })
    .await;
    let mut two = world.log_in(2).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    let mut answers = Vec::new();
    for typed in [
        ":rewardpoints user-2",
        ":rewardpoints user-2 0",
        ":rewardpoints nobody 5",
        ":rewardpoints user-2 5 other",
        ":rewardpoints USER-2 12",
        ":rtpoints user-2 -20 walks",
        ":reloadrewards",
    ] {
        tokio::time::sleep(std::time::Duration::from_millis(550)).await;
        talk(&mut one, typed).await;
        let body = one.until(WHISPER).await;
        let mut body = PacketReader::new(&body);
        body.read_i32().unwrap();
        answers.push(body.read_string().unwrap().into_owned());
    }
    let usage = "Usage: :rewardpoints <user> <points> [track]";
    assert_eq!(
        answers,
        [
            usage,
            usage,
            "nobody is not online.",
            "No such reward track.",
            "user-2 now has 12 points on walks (+12).",
            "user-2 now has 0 points on walks (-20).",
            "Reward tracks reloaded (1 active).",
        ]
    );
    for (points, has_changed) in [(12, false), (0, false), (0, true)] {
        let (tracks, changed, _) = shown(&mut two).await;
        assert_eq!((tracks[0].1, changed), (points, has_changed));
    }
}
