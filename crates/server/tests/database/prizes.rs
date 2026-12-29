//! What people have earned and waits for them.

use polaris_server::furniture::Catalogue;
use polaris_server::pet::Fauna;
use polaris_server::prize::Reward;
use polaris_server::prize::owed::OwedRecords as _;
use polaris_server::store::Store as _;
use polaris_server::task::{Effort, Status, name_of_reward};

use super::fixture::Fixture;
use super::tasks::PEOPLE;

const WAITING: &str = "SELECT COALESCE(GROUP_CONCAT(CONCAT_WS(' ', operation_id, reward_type, reward_extra, reward_amount, attempts) \
     ORDER BY operation_id), '') FROM users_pending_rewards";
const CREDITS: &str = "SELECT credits FROM users WHERE id = 7";

/// A hotel that has a place for what waits.
fn hotel() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    let has = hotel.has_column("users_pending_rewards", "operation_id");
    has.then_some(hotel)
}

#[test]
fn what_cannot_be_given_waits_and_is_given_once_it_can_be() {
    let Some(hotel) = hotel() else {
        return;
    };
    let (catalogue, fauna) = (Catalogue::default(), Fauna::default());
    let known = (&catalogue, &fauna);
    hotel.run("UPDATE users SET credits = 2147483647 WHERE id = 7;");
    let reward = Reward {
        kind: "credits".to_owned(),
        extra: String::new(),
        amount: 5,
    };
    let at = (20_000, 3);
    let present = reward.promise(7, name_of_reward(7, at), known);
    let claimed = Effort {
        repeats: 1,
        status: Status::Claimed,
    };
    let claim = hotel.store.claim_task(&present, (at, claimed), &fauna, 40);
    // They have taken it, and get it later.
    assert_eq!(claim.unwrap().unwrap().paid, []);
    let status = "SELECT status FROM users_daily_tasks WHERE user_id = 7";
    assert_eq!(hotel.ask(status), "2");
    let row = |tries| format!("daily_task:7:2024-10-04:3 points -1 5 {tries}");
    assert_eq!(hotel.ask(WAITING), row(0));

    let settle = || {
        let owed = hotel.store.owed(7).unwrap().remove(0);
        let present = owed.present(7, known);
        let settled = hotel
            .store
            .settle_owed(&owed.name, present.as_ref(), &fauna, 50);
        settled.unwrap()
    };
    assert!(settle().is_none());
    assert_eq!(hotel.ask(WAITING), row(1));
    hotel.run("UPDATE users SET credits = 100 WHERE id = 7;");
    assert_eq!(settle().unwrap().paid.len(), 1);
    assert_eq!(
        (hotel.ask(WAITING), hotel.ask(CREDITS)),
        (String::new(), "105".to_owned())
    );
    assert_eq!(hotel.store.owed(7).unwrap(), []);
}

#[test]
fn what_the_emulator_left_is_given_in_order_and_not_tried_forever() {
    let Some(hotel) = hotel() else {
        return;
    };
    hotel.run(
        "INSERT INTO users_pending_rewards \
             (operation_id, user_id, reward_type, reward_extra, reward_amount, attempts, created_at) VALUES \
             ('quest:7:1:9:points', 7, 'points', '-1', 5, 0, 9), ('quest:7:1:9:badge', 7, 'badge', 'TALKER', 1, 0, 9), \
             ('older', 7, 'furni', 'no_such_chair', 1, 9, 2), ('given up', 7, 'badge', 'LATE', 1, 10, 1), \
             ('of another', 8, 'badge', 'LATE', 1, 0, 1);",
    );
    let (catalogue, fauna) = (Catalogue::default(), Fauna::default());
    let owed = hotel.store.owed(7).unwrap();
    let names: Vec<&str> = owed.iter().map(|owed| &*owed.name).collect();
    assert_eq!(names, ["older", "quest:7:1:9:badge", "quest:7:1:9:points"]);
    let given = owed.iter().map(|owed| {
        let present = owed.present(7, (&catalogue, &fauna));
        let settled = hotel
            .store
            .settle_owed(&owed.name, present.as_ref(), &fauna, 50);
        settled.unwrap().is_some()
    });
    assert_eq!(given.collect::<Vec<_>>(), [false, true, true]);
    assert_eq!(hotel.store.owed(7).unwrap(), []);
    assert_eq!(hotel.ask(CREDITS), "105");
    let badges = "SELECT GROUP_CONCAT(badge_code) FROM users_badges WHERE user_id = 7";
    assert_eq!(hotel.ask(badges), "TALKER");
    // Whoever has been given it is not given it again.
    let again = owed[1].present(7, (&catalogue, &fauna));
    let again = hotel
        .store
        .settle_owed(&owed[1].name, again.as_ref(), &fauna, 51);
    assert_eq!(again.unwrap().unwrap().badges, []);
}
