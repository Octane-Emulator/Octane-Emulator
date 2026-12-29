//! The tasks of the day over a connection: doing them, and taking what there is for that.

use polaris_game::{Goal, OpenTo};
use polaris_protocol::PacketReader;
use polaris_server::club::Membership;
use polaris_server::prize::Reward;
use polaris_server::task::{Effort, Status, Task, day, left};

use crate::buying::shop;
use crate::memory::Tables;
use crate::people::{now, rooms, with};
use crate::quests::{on, quest};
use crate::world::{Client, World};

const BONUS: u16 = 670;
const LIST: u16 = 2900;
const MOVED: u16 = 9450;
const COMPLETED: u16 = 949;
const NEW_BADGE: u16 = 2493;
const NEW_THINGS: u16 = 2103;
const PET_ADDED: u16 = 2101;

pub(crate) fn reward(kind: &str, extra: &str, amount: i32) -> Reward {
    Reward {
        kind: kind.to_owned(),
        extra: extra.to_owned(),
        amount,
    }
}

pub(crate) fn task(id: i32, goal: Goal, needed: i32, reward: Reward) -> Task {
    Task {
        id,
        code: format!("task{id}"),
        goal,
        needed,
        is_bonus: false,
        reward,
        page: String::new(),
        image: "1".to_owned(),
        order: 0,
        open_to: OpenTo::None,
    }
}

/// Somebody has completed this task so many days ago.
fn completed(tables: &mut Tables, days_ago: i64, id: i32) {
    with(tables, 1, |account| {
        let effort = Effort {
            repeats: 1,
            status: Status::Completed,
        };
        let at = (day(now()) - days_ago, id);
        account.efforts.0.insert(at, effort);
    });
}

/// The tasks in a packet: which, how often it was done, and what there is still to do, and whether it is of today.
fn shown(body: &[u8]) -> Vec<(i32, i32, u8, bool)> {
    let mut body = PacketReader::new(body);
    let count = body.read_i32().unwrap();
    let tasks = (0..count).map(|_| {
        assert_eq!(body.read_i32().unwrap(), 0);
        let id = body.read_i32().unwrap();
        body.read_string().unwrap();
        body.read_string().unwrap();
        body.read_bool().unwrap();
        body.read_string().unwrap();
        body.read_string().unwrap();
        body.read_i32().unwrap();
        let repeats = body.read_i32().unwrap();
        let status = body.read_u8().unwrap();
        let left = body.read_i32().unwrap();
        assert_eq!(body.read_i32().unwrap(), 1);
        body.read_i16().unwrap();
        body.read_string().unwrap();
        body.read_string().unwrap();
        body.read_i32().unwrap();
        (id, repeats, status, left >= 0)
    });
    tasks.collect()
}

/// Which task somebody is further with, how often they have done it, and what there is still to do.
pub(crate) async fn moved(client: &mut Client) -> (i32, i32, u8) {
    let body = client.until(MOVED).await;
    let mut body = PacketReader::new(&body);
    body.read_i32().unwrap();
    (
        body.read_i32().unwrap(),
        body.read_i32().unwrap(),
        body.read_u8().unwrap(),
    )
}

async fn claim(client: &mut Client, id: i32) {
    client.say(4101, |body| body.write_i32(id)).await;
}

#[tokio::test]
async fn whoever_does_the_tasks_gets_what_there_is_for_them() {
    // It would be another day halfway.
    if left(now()) < 20 {
        return;
    }
    let world = World::with(|tables| {
        rooms(tables);
        tables.tasks.all = vec![
            Task {
                is_bonus: true,
                ..task(3, Goal::ClaimDailyTask, 1, reward("badge", "DAY", 1))
            },
            task(1, Goal::VisitRoom, 2, reward("duckets", "", 10)),
            task(2, Goal::Dance, 1, reward("credits", "", 5)),
        ];
        with(tables, 1, |account| {
            account.club = Membership {
                until: now() + 86_400,
                ..Membership::default()
            };
        });
    })
    .await;
    let mut one = world.let_in(1).await;
    let at_the_door = shown(&one.until(LIST).await);
    let fresh = [(1, 0, 0, true), (2, 0, 0, true), (3, 0, 0, true)];
    assert_eq!(at_the_door, fresh);
    one.until(1937).await;

    one.go_to(2).await;
    assert_eq!(moved(&mut one).await, (1, 1, 0));
    claim(&mut one, 1).await;
    one.go_to(1).await;
    one.go_to(2).await;
    assert_eq!(moved(&mut one).await, (1, 2, 1), "nobody is paid too soon");

    claim(&mut one, 1).await;
    assert_eq!(moved(&mut one).await, (1, 2, 2));
    // Those in the club get twice the duckets.
    world.keeps(|tables| tables.has(1, 0), 20).await;
    assert_eq!(moved(&mut one).await, (3, 1, 1));
    assert_eq!(shown(&one.until(BONUS).await), [(3, 1, 1, true)]);

    claim(&mut one, 3).await;
    one.until(NEW_BADGE).await;
    assert_eq!(moved(&mut one).await, (3, 1, 2));
    claim(&mut one, 1).await;
    one.say(4100, |_| {}).await;
    let all = shown(&one.until(LIST).await);
    assert_eq!(all, [(1, 2, 2, true), (2, 0, 0, true), (3, 1, 2, true)]);
    world.keeps(|tables| tables.has(1, 0), 20).await;
    let status = |tables: &mut Tables| tables.tasks.efforts[&(1, 3)].status;
    assert_eq!(world.change(status), Status::Claimed);
}

#[tokio::test]
async fn a_reward_of_the_days_before_can_still_be_taken() {
    let world = World::with(|tables| {
        shop(tables);
        tables.tasks.all = vec![
            task(1, Goal::Dance, 1, reward("furni", " chair ", 2)),
            task(2, Goal::Dance, 1, reward("pet", "3 1 FFFFFF Rex", 1)),
        ];
        completed(tables, 2, 1);
        completed(tables, 1, 2);
        completed(tables, 8, 2);
    })
    .await;
    let mut one = world.log_in(1).await;
    let yesterday = i32::try_from(day(now()) - 1).unwrap();
    let number = |days: i32, id| id + 1_000_000 * (1 + (yesterday - days) % 1000);
    let earlier = [number(1, 1), number(0, 2)];
    one.say(4100, |_| {}).await;
    let all = shown(&one.until(LIST).await);
    assert_eq!(all[2..], earlier.map(|id| (id, 1, 1, false)));

    claim(&mut one, earlier[0]).await;
    one.until(NEW_THINGS).await;
    one.until(NEW_THINGS).await;
    assert_eq!(moved(&mut one).await, (earlier[0], 1, 2));
    claim(&mut one, earlier[1]).await;
    one.until(PET_ADDED).await;
    assert_eq!(moved(&mut one).await, (earlier[1], 1, 2));
    one.say(4100, |_| {}).await;
    assert_eq!(shown(&one.until(LIST).await).len(), 2);
}

#[tokio::test]
async fn whoever_cannot_be_paid_is_paid_when_they_come_in_again() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.tasks.all = vec![task(1, Goal::Dance, 1, reward("diamonds", "", 10))];
        completed(tables, 0, 1);
        tables.money.insert((1, 5), i32::MAX);
    })
    .await;
    let mut one = world.log_in(1).await;
    claim(&mut one, 1).await;
    one.breathe().await;
    one.say(4100, |_| {}).await;
    let status = shown(&one.until(LIST).await)[0].2;
    assert_eq!(status, 2);
    world.change(|tables| {
        assert_eq!(tables.unpaid.len(), 1);
        tables.money.insert((1, 5), 3);
    });
    drop(one);
    let _again = world.log_in(1).await;
    world.keeps(|tables| tables.has(1, 5), 13).await;
    world.keeps(|tables| tables.unpaid.len(), 0).await;
}

#[tokio::test]
async fn a_task_that_asks_for_less_now_is_completed_by_the_next_time() {
    if left(now()) < 20 {
        return;
    }
    let world = World::with(|tables| {
        rooms(tables);
        tables.tasks.all = vec![task(1, Goal::VisitRoom, 3, reward("credits", "", 5))];
        with(tables, 1, |account| {
            let effort = Effort {
                repeats: 3,
                status: Status::Open,
            };
            account.efforts.0.insert((day(now()), 1), effort);
        });
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(2).await;
    assert_eq!(moved(&mut one).await, (1, 3, 1));
}

#[tokio::test]
async fn a_completed_quest_counts_for_a_task() {
    let world = World::with(|tables| {
        rooms(tables);
        tables.quests.all = vec![quest(1, "walk", Goal::VisitRoom, 1)];
        on(tables, 1, 1, 0);
        tables.tasks.all = vec![task(1, Goal::CompleteQuest, 3, reward("credits", "", 5))];
    })
    .await;
    let mut one = world.log_in(1).await;
    one.go_to(2).await;
    one.until(COMPLETED).await;
    assert_eq!(moved(&mut one).await, (1, 1, 0));
}
