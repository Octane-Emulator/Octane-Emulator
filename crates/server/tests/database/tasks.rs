//! The tasks of the day, and what people have done of them.

use octane_game::{Goal, OpenTo};
use octane_server::furniture::Catalogue;
use octane_server::pet::Fauna;
use octane_server::prize::{Present, Reward};
use octane_server::purse::Currency;
use octane_server::shop::Good;
use octane_server::store::Store as _;
use octane_server::task::{Effort, Status, name_of_reward};

use super::fixture::Fixture;

pub(crate) const PEOPLE: &str = "
INSERT INTO users (id, username, password, mail, account_created, ip_register, ip_current, machine_id, credits) VALUES
    (7, 'ada', '', '', 1, '', '', '', 100);
INSERT INTO users_settings (user_id) VALUES (7);
";

const TASKS: &str = "
DELETE FROM daily_tasks;
INSERT INTO daily_tasks (id, code, goal_type, required_repeats, is_bonus, reward_type, reward_extra, reward_amount, catalog_name, image_version, sort_order, enabled) VALUES
    (1, 'last', 'complete_quest', 1, 1, 'badge', 'BUSY', 1, 'page', '2', 0, 1),
    (2, 'second', 'WAVE', 3, 0, 'duckets', '', 5, '', '1', 2, 1),
    (3, 'first', 'talk_in_room', 0, 0, 'credits', '', 5, '', '1', 1, 1),
    (4, 'off', 'WAVE', 1, 0, 'credits', '', 5, '', '1', 1, 0),
    (5, 'odd', 'fly', 1, 0, 'credits', '', 5, '', '1', 1, 1);
";

pub(crate) fn money(kind: &str, amount: i32, name: String) -> Present {
    let reward = Reward {
        kind: kind.to_owned(),
        extra: String::new(),
        amount,
    };
    let known = (&Catalogue::default(), &Fauna::default());
    reward.present(7, name, known).unwrap()
}

#[test]
fn tasks_are_read_with_the_one_that_all_others_lead_up_to_last() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(TASKS);
    let tasks = hotel.store.tasks().unwrap();
    let ids: Vec<i32> = tasks.iter().map(|task| task.id).collect();
    assert_eq!(ids, [3, 2, 1]);
    assert_eq!((tasks[0].goal, tasks[0].needed), (Goal::Talk, 1));
    assert_eq!((tasks[1].goal, tasks[1].needed), (Goal::Wave, 3));
    let last = &tasks[2];
    assert_eq!((last.goal, last.is_bonus), (Goal::CompleteQuest, true));
    assert_eq!((&*last.page, &*last.image), ("page", "2"));
    assert_eq!((&*last.reward.kind, &*last.reward.extra), ("badge", "BUSY"));
}

#[test]
fn some_tasks_are_there_for_wired() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(TASKS);
    hotel.run("UPDATE daily_tasks SET goal_type = 'wired', goal_data = '*' WHERE id = 2;\n");
    let tasks = hotel.store.tasks().unwrap();
    let open_to = tasks.iter().map(|task| (task.id, task.open_to.clone()));
    let open_to: Vec<_> = open_to.collect();
    let right = [(3, OpenTo::None), (2, OpenTo::All), (1, OpenTo::None)];
    assert_eq!(open_to, right);
}

#[test]
fn a_reward_is_given_once_and_only_with_everything_else() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    hotel.run(TASKS);
    let (today, now) = {
        let day = hotel.ask("SELECT DATEDIFF(UTC_DATE(), '1970-01-01')");
        (day.parse::<i64>().unwrap(), 50)
    };
    let effort = |repeats, status| Effort { repeats, status };
    let done = effort(1, Status::Completed);
    let keep = |day, task, effort| hotel.store.keep_task(7, (day, task), effort, now).unwrap();
    keep(today, 2, effort(1, Status::Open));
    keep(today, 2, effort(2, Status::Open));
    keep(today - 1, 2, effort(2, Status::Open));
    keep(today - 1, 3, done);
    keep(today - 9, 3, done);
    let kept = "SELECT GROUP_CONCAT(CONCAT_WS(' ', task_id, repeats, status) ORDER BY task_day, task_id) \
         FROM users_daily_tasks WHERE user_id = 7";
    assert_eq!(hotel.ask(kept), "3 1 1,2 2 0,3 1 1,2 2 0");

    let at = (today - 1, 3);
    let name = name_of_reward(7, at);
    let claimed = effort(1, Status::Claimed);
    let claim = |present: &Present| {
        let fauna = Fauna::default();
        hotel.store.claim_task(present, (at, claimed), &fauna, now)
    };
    // Nothing of it is there when they cannot be paid.
    let much = money("credits", i32::MAX, name.clone());
    assert!(claim(&much).unwrap().is_none());
    assert_eq!(hotel.ask(kept), "3 1 1,2 2 0,3 1 1,2 2 0");

    let present = money("credits", 5, name);
    let receipt = claim(&present).unwrap().unwrap();
    let [(currency, amount, line)] = &receipt.paid[..] else {
        panic!("there is one line")
    };
    assert_eq!(
        (*currency, *amount, line.after),
        (Currency::CREDITS, 5, 105)
    );
    assert_eq!(hotel.ask(kept), "3 1 1,2 2 0,3 1 2,2 2 0");
    assert_eq!(claim(&present).unwrap(), None);
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 7"), "105");
}

#[test]
fn furniture_for_a_task_is_given_once_to_whoever_asks_for_it_twice() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    hotel.run(TASKS);
    hotel.run(
        "INSERT INTO items_base (id, sprite_id, item_name, public_name, type) VALUES (1, 1, 'chair', 'Chair', 's');",
    );
    let at = (20_000, 3);
    let effort = |status| Effort { repeats: 1, status };
    hotel
        .store
        .keep_task(7, at, effort(Status::Completed), 50)
        .unwrap();
    let present = Present {
        user: 7,
        pay: None,
        goods: vec![Good::piece(1, String::new())],
        owed: None,
    };
    let claim = || {
        let how = (at, effort(Status::Claimed));
        let fauna = Fauna::default();
        hotel.store.claim_task(&present, how, &fauna, 50).unwrap()
    };
    assert_eq!(claim().map(|receipt| receipt.furniture.len()), Some(1));
    // They have come back before that was written down, and nobody told the hotel.
    assert_eq!(claim(), None);
    assert_eq!(
        hotel.ask("SELECT COUNT(*) FROM items WHERE user_id = 7"),
        "1"
    );
}
