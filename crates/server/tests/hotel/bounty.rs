//! What a website has given to people who are in the hotel, and to those who are not.

use polaris_protocol::PacketReader;
use polaris_server::account::{Rank, Ranks};
use polaris_server::achievement::Achievement;
use polaris_server::chat::Bubble;
use polaris_server::clothing::Cloth;
use polaris_server::sample;
use polaris_server::track::Track;
use serde_json::json;

use crate::achievements::achievement;
use crate::crafting::table;
use crate::memory::Tables;
use crate::people::now;
use crate::world::{Client, World, number};

const PERMISSIONS: u16 = 411;
const STANDING: u16 = 954;
const WARDROBE: u16 = 1450;
const POINTS: u16 = 1968;
const NOTICE: u16 = 1992;
const FURTHER: u16 = 2107;
const TRACKS: u16 = 2327;
const BADGE: u16 = 2493;
const EFFECT: u16 = 2867;
const ALERT: u16 = 3801;
const BUBBLE: u16 = 2580;
const WHEEL: u16 = 9401;
const OPEN_WHEEL: u16 = 9301;
const DAY: i64 = 86_400;

/// Two rooms, and something of everything there is to give. There are users 1 to 3, and three ranks.
fn hotel(tables: &mut Tables) {
    table(tables);
    tables.ranks_of = (1..=3).map(|user| (user, 1)).collect();
    let rank = |id: i32, name: &str| Rank {
        id,
        name: name.to_owned(),
        ..sample::account(1).rank
    };
    let ranks = [rank(1, "Member"), rank(2, "Helper"), rank(3, "Boss")];
    tables.ranks = Ranks::new(ranks, [].into());
    for (name, says) in [
        (
            "commands.error.cmd_badge.already_owned",
            "%user% wears %badge%",
        ),
        (
            "commands.error.cmd_badge.already_owns",
            "%user% has %badge%",
        ),
        ("commands.succes.cmd_badge.given", "%badge% for %user%"),
        ("commands.generic.cmd_give_rank.new_rank", "You are id"),
    ] {
        tables.texts.insert(name.to_owned(), says.to_owned());
    }
    tables.achieved.achievements = vec![
        achievement(7, "Walk", &[(5, 0), (20, 0)]),
        Achievement {
            state: 0,
            ..achievement(9, "Shut", &[(1, 0)])
        },
    ];
    tables.bubbles = vec![Bubble {
        number: 77,
        sold_by: 12,
        stirs_furniture: true,
        gives_way: true,
        permission: String::new(),
    }];
    tables.clothing = vec![Cloth {
        id: 3,
        name: "clothing_hat".to_owned(),
        sets: vec![70],
    }];
    tables.tracks.all = vec![Track {
        id: "now".to_owned(),
        is_on: true,
        ..Track::default()
    }];
}

fn told(status: u8, message: &str) -> (u8, String) {
    (status, message.to_owned())
}

async fn numbers<const N: usize>(client: &mut Client, header: u16) -> [i32; N] {
    let body = client.until(header).await;
    let mut body = PacketReader::new(&body);
    [(); N].map(|()| body.read_i32().unwrap())
}

#[tokio::test]
async fn badges_are_given_once_each() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let give = |user, badge: &str| {
        let data = json!({"user_id": user, "badge": badge});
        world.order("givebadge", data)
    };
    assert_eq!(give(1, "A").await, told(0, "A for user-1"));
    let badge = one.until(BADGE).await;
    let mut badge = PacketReader::new(&badge);
    assert_eq!(badge.read_i32().unwrap(), 70);
    assert_eq!(badge.read_string().unwrap(), "A");
    let lines = "user-1 wears A\rB for user-1";
    assert_eq!(give(1, "A;B").await, told(1, lines));
    one.until(BADGE).await;
    assert_eq!(give(2, "A;A").await, told(0, "A for user-2"));
    assert_eq!(give(2, "A").await, told(1, "user-2 has A"));
    world.change(|tables| tables.is_down = true);
    assert_eq!(give(2, "C").await, told(4, "failed to give badge"));
}

#[tokio::test]
async fn whoever_is_here_sees_at_once_what_they_get() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    one.go_to(1).await;
    world.people_in(1, 1).await;
    let done = || told(0, "");
    let amount = |amount: i32| json!({"user_id": 1, "amount": amount});

    assert_eq!(world.order("giveachievementscore", amount(5)).await, done());
    assert_eq!(numbers(&mut one, POINTS).await, [5]);
    let score = |tables: &Tables| tables.achieved.scores.get(&1).copied();
    world.keeps(score, Some(5)).await;

    assert_eq!(
        world.order("giverewardtrackpoints", amount(30)).await,
        done()
    );
    one.until(TRACKS).await;
    let kept = |tables: &Tables| tables.tracks.points.get(&(1, "now".to_owned())).copied();
    world.keeps(kept, Some((30, false))).await;

    one.say(OPEN_WHEEL, |_| {}).await;
    let free: [i32; 2] = numbers(&mut one, WHEEL).await;
    assert_eq!(world.order("givewheelspins", amount(4)).await, done());
    assert_eq!(numbers(&mut one, WHEEL).await, [free[0], free[1] + 4]);

    let effect = json!({"user_id": 1, "effect_id": 9, "duration": 60, "amount": 2});
    assert_eq!(world.order("giveeffect", effect).await, done());
    assert_eq!(numbers(&mut one, EFFECT).await, [9, 0, 60]);
    assert_eq!(numbers(&mut one, EFFECT).await, [9, 0, 60]);

    let bubble = json!({"user_id": 1, "style_id": 77});
    assert_eq!(world.order("givechatstyle", bubble.clone()).await, done());
    let body = one.until(BUBBLE).await;
    assert_eq!(body, [1, 0, 0, 0, 77]);
    let owned = told(1, "chat style already owned");
    assert_eq!(world.order("givechatstyle", bubble).await, owned);

    let hat = json!({"user_id": 1, "clothing_id": 3});
    let granted = told(0, "granted clothing");
    assert_eq!(world.order("giveuserclothing", hat.clone()).await, granted);
    assert_eq!(number(&one.until(WARDROBE).await), 1);
    one.until(NOTICE).await;
    assert_eq!(world.order("giveuserclothing", hat).await, granted);
    assert_eq!(number(&one.until(WARDROBE).await), 1);
    one.until(NOTICE).await;

    assert_eq!(
        world.order("givemarketplacetokens", amount(6)).await,
        done()
    );
    let line = "1 gets 6 tokens".to_owned();
    assert!(world.change(|tables| tables.book.contains(&line)));
}

#[tokio::test]
async fn whoever_is_away_gets_it_when_they_come() {
    let world = World::with(hotel).await;
    let offline = || told(0, "offline");
    let amount = |amount: i32| json!({"user_id": 2, "amount": amount});
    assert_eq!(
        world.order("giveachievementscore", amount(5)).await,
        offline()
    );
    assert_eq!(
        world.order("giverewardtrackpoints", amount(3)).await,
        offline()
    );
    assert_eq!(world.order("givewheelspins", amount(4)).await, offline());
    let kept = world.change(|tables| {
        let points = tables.tracks.points[&(2, "now".to_owned())].0;
        (tables.achieved.scores[&2], points, tables.spins[&2].2)
    });
    assert_eq!(kept, (5, 3, 4));
    let nobody = json!({"user_id": 9, "amount": 5});
    let answer = world.order("givewheelspins", nobody).await;
    assert_eq!(answer, told(2, "user not found"));
}

#[tokio::test]
async fn a_secret_recipe_is_told_once() {
    let world = World::with(hotel).await;
    let _one = world.log_in(1).await;
    let give = |recipe: &str| {
        let data = json!({"user_id": 1, "recipe_name": recipe});
        world.order("giverecipe", data)
    };
    assert_eq!(give("nothing").await, told(1, "recipe not found"));
    assert_eq!(give("lamp").await, told(1, "recipe is not secret"));
    assert_eq!(give(" crown ").await, told(0, ""));
    assert_eq!(give("crown").await, told(1, "recipe already unlocked"));
}

#[tokio::test]
async fn somebody_gets_further_with_an_achievement() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let progress = |user: i32, by: i32| {
        let data = json!({"user_id": user, "achievement_id": 7, "progress": by});
        world.order("progressachievement", data)
    };
    let level = |user: i32, level: i32| {
        let data = json!({"user_id": user, "achievement": "Walk", "level": level});
        world.order("giveachievement", data)
    };
    let walked = |user| move |tables: &Tables| tables.achieved.of(user, "Walk");
    assert_eq!(progress(1, 2).await, told(0, ""));
    one.until(FURTHER).await;
    world.keeps(walked(1), 2).await;
    assert_eq!(level(1, 0).await, told(0, ""));
    one.until(FURTHER).await;
    world.keeps(walked(1), 5).await;
    assert_eq!(level(1, 1).await, told(1, "level already reached"));
    assert_eq!(level(1, 3).await, told(1, "level not found"));

    assert_eq!(progress(2, 3).await, told(0, "offline"));
    assert_eq!(level(2, 0).await, told(0, "offline"));
    let waits = |tables: &mut Tables| tables.achieved.waiting[&(2, 7)];
    assert_eq!(world.change(waits), 5);
    assert_eq!(progress(9, 3).await, told(2, ""));
    let shut = json!({"user_id": 1, "achievement_id": 9});
    let answer = world.order("giveachievement", shut).await;
    assert_eq!(answer, told(1, "achievement is disabled"));
}

#[tokio::test]
async fn a_rank_is_lent_and_the_one_before_it_is_kept() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let lend = |user: i32, rank: i32| {
        let data = json!({"user_id": user, "rank": rank, "duration": 1000});
        world.order("givetemporaryrank", data)
    };
    assert_eq!(lend(1, 2).await, told(0, ""));
    one.until(PERMISSIONS).await;
    let alert = one.until(ALERT).await;
    let alert = PacketReader::new(&alert)
        .read_string()
        .unwrap()
        .into_owned();
    assert_eq!(alert, "You are Helper");
    let term = |tables: &mut Tables| tables.temporary_ranks[&1];
    let (until, then) = world.change(term);
    assert!((until - now() - 1000).abs() < 5);
    assert_eq!(then, 1);
    // Once more, and it is longer.
    assert_eq!(lend(1, 2).await, told(0, ""));
    let (until, then) = world.change(term);
    assert!((until - now() - 2000).abs() < 5);
    assert_eq!(then, 1);
    assert_eq!(lend(1, 1).await, told(1, "user already has this rank"));
    assert_eq!(lend(2, 3).await, told(1, "rank exceeds rcon ceiling"));
    world.change(|tables| tables.ranks_of.insert(2, 3));
    assert_eq!(lend(2, 2).await, told(1, "user rank exceeds rcon ceiling"));
}

#[tokio::test]
async fn time_in_the_club_is_given_and_taken() {
    let world = World::with(hotel).await;
    let mut one = world.log_in(1).await;
    let change = |action: &str, seconds: i64| {
        let data = json!({
            "user_id": 1, "type": "HABBO_CLUB", "action": action, "duration": seconds,
        });
        world.order("modifysubscription", data)
    };
    let none = told(1, "user-1 does not have the HABBO_CLUB subscription");
    assert_eq!(change("remove", -1).await, none);
    let added = "Successfully added 864000 seconds to HABBO_CLUB on user-1";
    assert_eq!(change("add", 10 * DAY).await, told(0, added));
    assert!(one.until(STANDING).await.starts_with(b"\0\x0ahabbo_club"));
    one.until(PERMISSIONS).await;
    let left = |tables: &mut Tables| tables.memberships[&1].left(now());
    let is_near = |left: i64, days: i64| (left - days * DAY).abs() < 5;
    assert!(is_near(world.change(left), 10));
    let taken = "Successfully removed 86400 seconds from HABBO_CLUB on user-1";
    assert_eq!(change("-", DAY).await, told(0, taken));
    one.until(STANDING).await;
    one.until(PERMISSIONS).await;
    assert!(is_near(world.change(left), 9));
    let gone = "Successfully removed HABBO_CLUB sub from user-1";
    assert_eq!(change("r", -1).await, told(0, gone));
    one.until(STANDING).await;
    assert_eq!(world.change(left), 0);
}
