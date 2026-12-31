//! Quests over a connection: taking them, doing what they ask for, and what there is for that.

use std::time::Duration;

use octane_game::{Goal, OpenTo};
use octane_protocol::PacketReader;
use octane_server::House;
use octane_server::club::Membership;
use octane_server::friend::FriendCare;
use octane_server::purse::Currency;
use octane_server::quest::{Pursuit, Quest};

use crate::buying::{buy, quick, shop};
use crate::estate::{some_rooms, wish};
use crate::friends::{nothing, people};
use crate::memory::Tables;
use crate::people::{now, rooms, talk, with};
use crate::tasks::{reward, task};
use crate::world::{Client, World};

const TRACKED: u16 = 230;
const COMPLETED: u16 = 949;
const SEASONAL: u16 = 1122;
const OF_TODAY: u16 = 1878;
const STOPPED: u16 = 3027;
const LIST: u16 = 3625;
const NEW_BADGE: u16 = 2493;
const FRIEND_DOES: u16 = 3082;

pub(crate) fn quest(id: i32, campaign: &str, goal: Goal, needed: i32) -> Quest {
    Quest {
        id,
        campaign: campaign.to_owned(),
        code: format!("step{id}"),
        chain: String::new(),
        order: id,
        goal,
        needed,
        currency: Currency::DUCKETS,
        reward: 10,
        badge: String::new(),
        is_easy: true,
        is_daily: campaign == "daily",
        lasts: 0,
        page: String::new(),
        image: "1".to_owned(),
        starts_at: 0,
        ends_at: 0,
        open_to: OpenTo::None,
    }
}

/// Somebody is on this quest, and has done so much of it.
pub(crate) fn on(tables: &mut Tables, user: i32, quest: i32, progress: i32) {
    with(tables, user, |account| {
        let pursuit = Pursuit {
            progress,
            is_accepted: true,
            accepted_at: now() - 60,
            completed_at: 0,
        };
        account.quests.0.insert(quest, pursuit);
    });
}

/// The quest a client is shown: which, whether they are on it, and how much of it they have done.
fn shown(body: &mut PacketReader<'_>) -> (i32, bool, i32) {
    body.read_string().unwrap();
    for _ in 0..3 {
        body.read_i32().unwrap();
    }
    let (id, is_accepted) = (body.read_i32().unwrap(), body.read_bool().unwrap());
    body.read_string().unwrap();
    body.read_string().unwrap();
    body.read_i32().unwrap();
    body.read_string().unwrap();
    let done = body.read_i32().unwrap();
    for _ in 0..2 {
        body.read_i32().unwrap();
    }
    body.read_string().unwrap();
    body.read_string().unwrap();
    body.read_bool().unwrap();
    if body.read_bool().unwrap() {
        body.read_i32().unwrap();
    }
    (id, is_accepted, done)
}

pub(crate) async fn tracked(client: &mut Client) -> (i32, bool, i32) {
    shown(&mut PacketReader::new(&client.until(TRACKED).await))
}

/// Which quest somebody no longer is on, and whether that is because its time is over.
async fn stopped(client: &mut Client) -> (bool, i32) {
    let body = client.until(STOPPED).await;
    let mut body = PacketReader::new(&body);
    let is_over = body.read_bool().unwrap();
    let (id, is_accepted, _) = shown(&mut body);
    assert!(!is_accepted);
    (is_over, id)
}

async fn list(client: &mut Client, ask: u16, answer: u16) -> Vec<(i32, bool, i32)> {
    client.say(ask, |_| {}).await;
    let body = client.until(answer).await;
    let mut body = PacketReader::new(&body);
    let count = body.read_i32().unwrap();
    (0..count).map(|_| shown(&mut body)).collect()
}

async fn number(client: &mut Client, header: u16, number: i32) {
    client.say(header, |body| body.write_i32(number)).await;
}

#[tokio::test]
async fn somebody_is_on_one_quest_at_a_time() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.quests.all = vec![
            quest(1, "chat", Goal::Talk, 5),
            quest(2, "chat", Goal::Talk, 5),
            quest(3, "walk", Goal::VisitRoom, 5),
        ];
    })
    .await;
    let mut one = world.log_in(1).await;
    let all = list(&mut one, 3333, LIST).await;
    assert_eq!(all, [(1, false, 0), (3, false, 0)]);

    // The second of a campaign has to wait for the first.
    number(&mut one, 3604, 2).await;
    number(&mut one, 3604, 1).await;
    assert_eq!(tracked(&mut one).await, (1, true, 0));
    one.say(1697, |body| body.write_string("walk").unwrap())
        .await;
    assert_eq!(stopped(&mut one).await, (false, 1));
    assert_eq!(tracked(&mut one).await, (3, true, 0));

    number(&mut one, 2397, 1).await;
    number(&mut one, 2397, 3).await;
    assert_eq!(stopped(&mut one).await, (false, 3));
    let is_on = |tables: &Tables, id| tables.quests.pursuits[&(1, id)].is_accepted;
    world
        .wait_for(|tables| !is_on(tables, 1) && !is_on(tables, 3))
        .await;
}

#[tokio::test]
async fn whoever_completes_a_quest_is_rewarded_and_goes_on_with_the_next() {
    let world = World::with(|tables| {
        people(&[(1, &[2]), (2, &[1])], nothing)(tables);
        rooms(tables);
        tables.quests.all = vec![
            Quest {
                badge: "TALKER".to_owned(),
                ..quest(1, "chat", Goal::Talk, 2)
            },
            quest(2, "chat", Goal::Talk, 5),
        ];
        on(tables, 1, 1, 0);
    })
    .await;
    let mut two = world.log_in(2).await;
    let mut one = world.let_in(1).await;
    assert_eq!(tracked(&mut one).await, (1, true, 0));
    one.go_to(1).await;
    // There is nobody to hear it.
    talk(&mut one, "is anybody there?").await;
    two.go_to(1).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    talk(&mut one, "hello").await;
    assert_eq!(tracked(&mut one).await, (1, true, 1));
    tokio::time::sleep(Duration::from_millis(800)).await;
    talk(&mut one, "how are you?").await;
    one.until(NEW_BADGE).await;
    let completed = one.until(COMPLETED).await;
    let completed = shown(&mut PacketReader::new(&completed));
    assert_eq!(completed, (1, false, 2));
    let news = two.until(FRIEND_DOES).await;
    let mut news = PacketReader::new(&news);
    assert_eq!(news.read_string().unwrap(), "1");
    assert_eq!(news.read_i32().unwrap(), 2);
    assert_eq!(news.read_string().unwrap(), "chat.step1");
    world.keeps(|tables| tables.has(1, 0), 10).await;

    one.say(2750, |_| {}).await;
    assert_eq!(tracked(&mut one).await, (2, true, 0));
    tokio::time::sleep(Duration::from_millis(800)).await;
    talk(&mut one, "well").await;
    assert_eq!(tracked(&mut one).await, (2, true, 1));
}

#[tokio::test]
async fn members_of_the_club_get_twice_the_duckets_and_not_twice_of_anything_else() {
    for (currency, right) in [(Currency::DUCKETS, 20), (Currency::new(5), 10)] {
        let world = World::with(|tables| {
            rooms(tables);
            tables.quests.all = vec![Quest {
                currency,
                ..quest(1, "walk", Goal::VisitRoom, 1)
            }];
            on(tables, 1, 1, 0);
            with(tables, 1, |account| {
                account.club = Membership {
                    until: now() + 86_400,
                    ..Membership::default()
                };
            });
        })
        .await;
        let mut one = world.log_in(1).await;
        let before = world.change(|tables| tables.has(1, currency.get()));
        one.go_to(2).await;
        one.until(COMPLETED).await;
        world
            .keeps(|tables| tables.has(1, currency.get()) - before, right)
            .await;
    }
}

#[tokio::test]
async fn whoever_cannot_be_paid_has_not_completed_it() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.quests.all = vec![quest(1, "walk", Goal::VisitRoom, 3)];
        on(tables, 1, 1, 2);
        tables.money.insert((1, 0), i32::MAX);
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(2).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    let all = list(&mut one, 3333, LIST).await;
    assert_eq!(all, [(1, true, 2)]);
}

#[tokio::test]
async fn whoever_comes_back_before_it_is_written_down_is_paid_once() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.quests.all = vec![quest(1, "walk", Goal::VisitRoom, 1)];
        tables.tasks.all = vec![task(1, Goal::CompleteQuest, 3, reward("credits", "", 5))];
        // Their account was read before the database had written down that they were done.
        on(tables, 1, 1, 0);
        let done = Pursuit {
            progress: 1,
            is_accepted: false,
            accepted_at: now() - 60,
            completed_at: now() - 1,
        };
        tables.quests.pursuits.insert((1, 1), done);
    })
    .await;
    let mut one = world.log_in(1).await;
    let before = world.change(|tables| tables.has(1, 0));
    one.go_to(2).await;
    one.until(COMPLETED).await;
    let has = world.change(|tables| tables.has(1, 0));
    assert_eq!(has, before);
    assert_eq!(list(&mut one, 3333, LIST).await, [(0, false, 0)]);
    // Nor have they completed one more.
    assert!(world.change(|tables| tables.tasks.efforts.is_empty()));
}

#[tokio::test]
async fn a_quest_whose_time_is_over_no_longer_counts() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.quests.all = vec![
            Quest {
                ends_at: now() - 5,
                lasts: 60,
                ..quest(1, "season", Goal::VisitRoom, 1)
            },
            Quest {
                lasts: 60,
                ..quest(2, "season", Goal::VisitRoom, 1)
            },
        ];
        on(tables, 1, 1, 0);
    })
    .await;
    let mut one = world.let_in(1).await;
    assert_eq!(stopped(&mut one).await, (true, 1));
    one.until(1937).await;
    one.go_to(2).await;
    assert_eq!(list(&mut one, 3333, LIST).await, []);
    let seasonal = list(&mut one, 1190, SEASONAL).await;
    assert_eq!(seasonal, [(2, false, 0)]);
}

#[tokio::test]
async fn one_of_the_day_can_be_picked_and_given_up() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.quests.all = vec![
            quest(1, "daily", Goal::Talk, 5),
            quest(2, "daily", Goal::Talk, 5),
        ];
        // They did the first of them yesterday, or longer ago.
        with(tables, 1, |account| {
            let pursuit = Pursuit {
                progress: 5,
                is_accepted: false,
                accepted_at: 5,
                completed_at: 6,
            };
            account.quests.0.insert(1, pursuit);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    let mut asked = Vec::new();
    for index in [1, 2] {
        one.say(2486, |body| {
            body.write_bool(true);
            body.write_i32(index);
        })
        .await;
        let body = one.until(OF_TODAY).await;
        let mut body = PacketReader::new(&body);
        assert!(body.read_bool().unwrap());
        asked.push(shown(&mut body).0);
        assert_eq!(body.read_i32().unwrap(), 2);
    }
    assert_eq!(asked, [2, 1]);
    number(&mut one, 793, 1).await;
    assert_eq!(tracked(&mut one).await, (1, true, 0));
    one.say(3133, |_| {}).await;
    assert_eq!(stopped(&mut one).await, (false, 1));
}

/// A hotel with two friends in it, of whom the first is on a quest for this.
async fn friends_with(goal: Goal) -> (World, Client, Client) {
    let house = House {
        friends: FriendCare {
            tells_quests: false,
            ..World::house().friends
        },
        ..World::house()
    };
    let world = World::open(house, |tables| {
        some_rooms(tables);
        people(&[(1, &[2]), (2, &[1]), (3, &[])], nothing)(tables);
        tables.quests.all = vec![quest(1, "some", goal, 9)];
        on(tables, 1, 1, 0);
    })
    .await;
    let two = world.log_in(2).await;
    let one = world.log_in(1).await;
    (world, one, two)
}

#[tokio::test]
async fn it_counts_what_people_do_with_their_friends() {
    let ((_world, mut one, _two), done) = (friends_with(Goal::RequestFriend).await, (1, true, 1));
    one.say(3157, |body| body.write_string("user-3").unwrap())
        .await;
    assert_eq!(tracked(&mut one).await, done);

    let (_world, mut one, _two) = friends_with(Goal::SetRelation).await;
    for relation in [2, 2, 0, 1] {
        one.say(3768, |body| {
            body.write_i32(2);
            body.write_i32(relation);
        })
        .await;
    }
    assert_eq!(tracked(&mut one).await, done);
    assert_eq!(
        tracked(&mut one).await,
        (1, true, 2),
        "neither again nor none"
    );

    let (_world, mut one, mut two) = friends_with(Goal::FollowFriend).await;
    two.go_to(2).await;
    number(&mut one, 3997, 2).await;
    assert_eq!(tracked(&mut one).await, done);

    let (_world, mut one, _two) = friends_with(Goal::WriteToFriend).await;
    one.say(3567, |body| {
        body.write_i32(2);
        body.write_string("hello").unwrap();
    })
    .await;
    assert_eq!(tracked(&mut one).await, done);

    let (_world, mut one, _two) = friends_with(Goal::InviteFriends).await;
    one.say(1276, |body| {
        body.write_i32(1);
        body.write_i32(2);
        body.write_string("come").unwrap();
    })
    .await;
    assert_eq!(tracked(&mut one).await, done);
}

#[tokio::test]
async fn it_counts_to_make_a_room_and_to_buy_furniture() {
    let (_world, mut one, _two) = friends_with(Goal::CreateRoom).await;
    wish(&mut one, "a new room", 2).await;
    assert_eq!(tracked(&mut one).await, (1, true, 1));

    let world = World::open(quick(), |tables| {
        shop(tables);
        tables.quests.all = vec![quest(1, "shop", Goal::BuyFurniture, 9)];
        on(tables, 1, 1, 0);
    })
    .await;
    let mut one = world.log_in(1).await;
    // A badge is no furniture.
    buy(&mut one, 1, 4, "", 1).await;
    buy(&mut one, 1, 1, "", 1).await;
    assert_eq!(tracked(&mut one).await, (1, true, 1));
    one.so_far().await;
    let kept = world.change(|tables| tables.quests.pursuits[&(1, 1)]);
    assert_eq!(kept.progress, 1);
}
