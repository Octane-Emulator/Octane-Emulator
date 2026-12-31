//! Quests, and how far people are with them.

use octane_game::{Goal, OpenTo};
use octane_server::purse::{Booking, Currency};
use octane_server::quest::{Completion, Pursuit};
use octane_server::store::Store as _;

use super::fixture::Fixture;

const QUESTS: &str = "
DELETE FROM quests;
INSERT INTO users (id, username, password, mail, account_created, ip_register, ip_current, machine_id, credits) VALUES
    (7, 'ada', '', '', 1, '', '', '', 100);
INSERT INTO users_settings (user_id) VALUES (7);
INSERT INTO quests (id, campaign_code, code, sort_order, goal_type, goal_count, reward_type, reward_amount, reward_badge, easy, daily, seasonal_seconds, enabled) VALUES
    (1, 'chat', 'b', 2, 'chat_with_someone', 0, -1, 5, 'TALKER', 0, 0, 60, 1),
    (2, 'chat', 'a', 1, ' use_furni ', 3, 0, 0, '', 1, 0, 0, 1),
    (3, 'chat', 'c', 3, 'fly', 3, 0, 0, '', 1, 0, 0, 1),
    (4, 'away', 'd', 4, 'WAVE', 3, 0, 0, '', 1, 0, 0, 0),
    (5, 'a day', 'e', 5, 'WAVE', 3, 0, 0, '', 1, 1, 0, 1);
";

/// Two that wired gets people further with, in two rooms and in none.
const FOR_WIRED: &str = "
UPDATE quests SET goal_data = '7' WHERE id = 2;
INSERT INTO quests (id, campaign_code, code, sort_order, goal_type, goal_data, goal_count) VALUES
    (6, 'wired', 'f', 6, 'WIRED', ' 7, x;8', 3), (7, 'wired', 'g', 7, 'wired', '', 3);
";

#[test]
fn quests_are_read_that_are_on_and_that_somebody_knows() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(QUESTS);
    let quests = hotel.store.quests().unwrap();
    let ids: Vec<i32> = quests.iter().map(|quest| quest.id).collect();
    assert_eq!(ids, [5, 2, 1]);
    let [daily, second, first] = &quests[..] else {
        panic!("there are three")
    };
    assert!(daily.is_daily && !second.is_daily);
    assert_eq!((second.goal, first.goal), (Goal::UseFurniture, Goal::Talk));
    assert_eq!((second.needed, first.needed), (3, 1));
    assert_eq!((first.currency, first.reward), (Currency::CREDITS, 5));
    assert_eq!((first.lasts, first.is_easy), (60, false));
    assert_eq!((first.starts_at, first.ends_at), (0, 0));
}

#[test]
fn some_quests_are_there_for_wired() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(QUESTS);
    hotel.run(FOR_WIRED);
    let quests = hotel.store.quests().unwrap();
    let open_to = |id| {
        let quest = quests.iter().find(|quest| quest.id == id).unwrap();
        (quest.goal, quest.open_to.clone())
    };
    assert_eq!(open_to(2), (Goal::UseFurniture, OpenTo::None));
    assert_eq!(open_to(6), (Goal::Wired, OpenTo::named(" 7, x;8")));
    assert_ne!(open_to(6).1, OpenTo::None);
    assert_eq!(open_to(7), (Goal::Wired, OpenTo::named("")));
}

#[test]
fn it_is_kept_how_far_somebody_is_and_what_they_got() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(QUESTS);
    let on = Pursuit {
        progress: 1,
        is_accepted: true,
        accepted_at: 50,
        completed_at: 0,
    };
    hotel
        .store
        .keep_quest(7, (1, false), Pursuit::default())
        .unwrap();
    hotel.store.keep_quest(7, (1, false), on).unwrap();
    let kept = "SELECT GROUP_CONCAT(CONCAT_WS(' ', quest_id, progress, accepted, accepted_at, completed_at)) \
         FROM users_quests WHERE user_id = 7";
    assert_eq!(hotel.ask(kept), "1 1 1 50 0");

    let mut done = Completion {
        user: 7,
        quest: 1,
        is_daily: false,
        pursuit: Pursuit {
            is_accepted: false,
            completed_at: 90,
            ..on
        },
        pay: Some(Booking::grant(7, Currency::CREDITS, 5, "quests.reward")),
        badge: "TALKER".to_owned(),
    };
    let rewards = hotel.store.complete_quest(&done).unwrap().unwrap();
    assert_eq!(rewards.paid.unwrap().after, 105);
    assert_eq!(rewards.badge.unwrap().code, "TALKER");
    assert_eq!(hotel.ask(kept), "1 1 0 50 90");

    // Whoever has the badge does not get it again.
    done.quest = 2;
    done.pay = None;
    let rewards = hotel.store.complete_quest(&done).unwrap().unwrap();
    assert_eq!((rewards.paid, rewards.badge), (None, None));

    // Nothing of it is there when they cannot be paid.
    done.quest = 5;
    done.pay = Some(Booking::grant(
        7,
        Currency::CREDITS,
        i32::MAX,
        "quests.reward",
    ));
    assert_eq!(hotel.store.complete_quest(&done).unwrap(), None);
    let count = "SELECT COUNT(*) FROM users_quests WHERE user_id = 7";
    assert_eq!(hotel.ask(count), "2");
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 7"), "105");
}

#[test]
fn whoever_has_completed_a_quest_is_not_paid_for_it_again() {
    const DAY: i64 = 86_400;
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(QUESTS);
    let done = |quest, is_daily, accepted_at, completed_at| Completion {
        user: 7,
        quest,
        is_daily,
        pursuit: Pursuit {
            progress: 1,
            is_accepted: false,
            accepted_at,
            completed_at,
        },
        pay: Some(Booking::grant(7, Currency::CREDITS, 5, "quests.reward")),
        badge: "TALKER".to_owned(),
    };
    let complete = |done: &Completion| {
        let rewards = hotel.store.complete_quest(done).unwrap().unwrap();
        (rewards.was_done, rewards.paid.is_some())
    };
    let kept = |quest: i32| {
        hotel.ask(&format!(
            "SELECT CONCAT_WS(' ', progress, accepted, accepted_at, completed_at) \
             FROM users_quests WHERE user_id = 7 AND quest_id = {quest}"
        ))
    };
    for (quest, is_daily) in [(1, false), (5, true)] {
        let since = 5 * DAY;
        let first = done(quest, is_daily, since, since + 9);
        assert_eq!(complete(&first), (false, true));
        // They come back before that is written down, and the hotel takes them to be on it still, or has them take it again.
        assert_eq!(
            complete(&done(quest, is_daily, since, since + 20)),
            (true, false)
        );
        let again = Pursuit {
            is_accepted: true,
            completed_at: 0,
            ..done(quest, is_daily, since + 30, 0).pursuit
        };
        hotel.store.keep_quest(7, (quest, is_daily), again).unwrap();
        assert_eq!(kept(quest), format!("1 0 {since} {}", since + 9));
        assert_eq!(
            complete(&done(quest, is_daily, since + 30, since + 40)),
            (true, false)
        );
        // One of the day is there again on the next, and no other is.
        let next = done(quest, is_daily, since + DAY, since + DAY + 3);
        assert_eq!(complete(&next), (!is_daily, is_daily));
    }
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 7"), "115");
}

#[test]
fn a_campaign_starts_and_stops_its_quests() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    if !hotel.has_column("campaign_schedule", "code") {
        return;
    }
    hotel.run(QUESTS);
    hotel.run(
        "UPDATE quests SET campaign_code = 'chat_3', starts_at = 5 WHERE id = 1; \
         INSERT INTO campaign_schedule (code, enabled, starts_at, ends_at) VALUES \
             ('Chat', 1, 3, 9), ('A day', 0, 0, 0);",
    );
    let quests = hotel.store.quests().unwrap();
    let times = quests
        .iter()
        .map(|quest| (quest.id, quest.starts_at, quest.ends_at));
    // The first belongs to a season, of which there is a quest for each day.
    assert_eq!(times.collect::<Vec<_>>(), [(2, 3, 9), (1, 5, 9)]);
}
