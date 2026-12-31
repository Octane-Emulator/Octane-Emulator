//! Reward tracks, how far people are on them, and changing them.

use octane_game::Goal;
use octane_server::pet::Fauna;
use octane_server::prize::Reward;
use octane_server::store::Store as _;
use octane_server::track::edit::{Edit, Form};
use octane_server::track::{Level, Paid, Prize, Task, Times, Tracks, name_of_prize};

use super::fixture::Fixture;
use super::tasks::{PEOPLE, money};

const NONE: &str = "
DELETE FROM reward_track_texts;
DELETE FROM reward_track_prizes;
DELETE FROM reward_track_task_levels;
DELETE FROM reward_track_tasks;
DELETE FROM reward_tracks;
";

fn form(id: &str, order: i32) -> Edit {
    Edit::Track(Form {
        id: id.to_owned(),
        theme: "blue".to_owned(),
        order,
        has_premium: true,
        boost: 150,
        at_once: 4,
        diamonds: 2,
        credits: 30,
        is_on: true,
        ..Form::default()
    })
}

fn task(action: &str) -> Edit {
    let level = |needed, is_premium| Level {
        needed,
        points: needed * 2,
        is_premium,
    };
    let task = Task {
        id: "talk".to_owned(),
        action: action.to_owned(),
        goal: Goal::named(action),
        levels: vec![level(1, false), level(4, true)],
        ..Task::default()
    };
    Edit::Task("summer".to_owned(), task)
}

fn prize(kind: &str) -> Edit {
    let prize = Prize {
        id: "coins".to_owned(),
        needed: 5,
        reward: Reward {
            kind: kind.to_owned(),
            extra: String::new(),
            amount: 5,
        },
        ..Prize::default()
    };
    Edit::Prize("summer".to_owned(), prize)
}

fn delete(what: &str, id: &str) -> Edit {
    Edit::Delete {
        what: what.to_owned(),
        track: "summer".to_owned(),
        id: id.to_owned(),
    }
}

/// A hotel with one track, a task and a prize on it.
fn with_a_track() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    hotel.run(NONE);
    for edit in [form("summer", 2), task("talk_in_room"), prize(" Credits ")] {
        hotel.store.edit_track(&edit, 1234).unwrap();
    }
    Some(hotel)
}

#[test]
fn what_staff_change_is_what_there_is() {
    let Some(hotel) = with_a_track() else {
        return;
    };
    let edit = |edit: &Edit| hotel.store.edit_track(edit, 9999).unwrap();
    edit(&form("spring", 1));
    edit(&form("summer", 3));
    let texts = [("name", "Summer"), ("about", " ")];
    let texts = texts.map(|(name, text)| (name.to_owned(), text.to_owned()));
    edit(&Edit::Texts("summer".to_owned(), texts.into()));
    let tracks = hotel.store.tracks().unwrap();
    let [spring, summer] = &tracks[..] else {
        panic!("there are two")
    };
    assert_eq!((&*spring.id, spring.made_at), ("spring", 9999));
    // One that was there already is as old as it was.
    assert_eq!(
        (&*summer.id, summer.order, summer.made_at),
        ("summer", 3, 1234)
    );
    assert!((summer.premium.boost - 1.5).abs() < f64::EPSILON);
    assert_eq!(summer.texts.len(), 1);
    assert_eq!(summer.tasks[0].goal, Some(Goal::Talk));
    let levels = summer.tasks[0].levels.iter();
    let levels: Vec<_> = levels.map(|level| (level.needed, level.points)).collect();
    assert_eq!(levels, [(1, 2), (4, 8)]);
    assert_eq!(summer.prizes[0].reward.kind, "credits");
}

#[test]
fn a_task_that_becomes_another_starts_over_and_what_is_gone_is_gone_for_all() {
    let Some(hotel) = with_a_track() else {
        return;
    };
    let edit = |edit: &Edit| hotel.store.edit_track(edit, 1).unwrap();
    let times = Times { now: 3, most: 5 };
    let keep = || {
        let kept = hotel.store.keep_times(7, ("summer", "talk"), times);
        kept.unwrap();
    };
    let count = "SELECT CONCAT_WS(' ', (SELECT COUNT(*) FROM users_reward_track_tasks WHERE user_id = 7), \
         (SELECT COUNT(*) FROM users_reward_track_prizes WHERE user_id = 7), \
         (SELECT COUNT(*) FROM users_reward_tracks WHERE user_id = 7))";
    keep();
    assert!(!edit(&task("TALK_IN_ROOM")));
    assert_eq!(hotel.ask(count), "1 0 0");
    assert!(edit(&task("WAVE")));
    assert_eq!(hotel.ask(count), "0 0 0");

    keep();
    hotel.store.keep_points(7, "summer", 5, false).unwrap();
    let present = money("credits", 5, "a prize".to_owned());
    let fauna = Fauna::default();
    let claimed = hotel
        .store
        .claim_prize(&present, ("summer", "coins"), &fauna, 1);
    assert!(claimed.unwrap().is_some());
    assert_eq!(hotel.ask(count), "1 1 1");
    edit(&delete("task", "talk"));
    assert_eq!(hotel.ask(count), "0 1 1");
    edit(&delete("prize", "coins"));
    assert_eq!(hotel.ask(count), "0 0 1");
    edit(&delete("track", ""));
    assert_eq!(hotel.ask(count), "0 0 0");
    assert_eq!(hotel.store.tracks().unwrap(), []);
}

#[test]
fn a_prize_is_given_once_and_only_when_it_can_be() {
    let Some(hotel) = with_a_track() else {
        return;
    };
    let fauna = Fauna::default();
    let claim = |amount, now| {
        let present = money("credits", amount, name_of_prize(7, "summer", "coins", now));
        let which = ("summer", "coins");
        hotel
            .store
            .claim_prize(&present, which, &fauna, now)
            .unwrap()
    };
    let count = || {
        hotel
            .store
            .prizes_taken()
            .unwrap()
            .into_values()
            .sum::<i32>()
    };
    assert!(claim(i32::MAX, 5).is_none());
    assert_eq!(count(), 0);
    assert!(claim(5, 5).is_some());
    assert!(claim(5, 6).is_none());
    assert_eq!(count(), 1);
    assert_eq!(hotel.ask("SELECT credits FROM users WHERE id = 7"), "105");
}

#[test]
fn more_of_a_track_is_paid_for_once_and_never_lost() {
    let Some(hotel) = with_a_track() else {
        return;
    };
    let track = hotel.store.tracks().unwrap().remove(0);
    let price = track.price(7);
    let upgrade = || hotel.store.upgrade_track(7, "summer", &price, 4).unwrap();
    let kept = "SELECT CONCAT(points, ' ', premium) FROM users_reward_tracks WHERE user_id = 7";
    let credits = "SELECT credits FROM users WHERE id = 7";
    hotel.store.keep_points(7, "summer", 6, false).unwrap();
    // There are credits enough, but no diamonds.
    assert_eq!(upgrade(), Paid::TooPoor);
    assert_eq!(
        (hotel.ask(kept), hotel.ask(credits)),
        ("6 0".into(), "100".into())
    );

    hotel.run("REPLACE INTO users_currency (user_id, type, amount) VALUES (7, 5, 3)");
    let Paid::Done(paid) = upgrade() else {
        panic!("they have enough")
    };
    let paid: Vec<_> = paid
        .iter()
        .map(|(_, much, line)| (*much, line.after))
        .collect();
    assert_eq!(paid, [(-30, 70), (-2, 1)]);
    assert_eq!(hotel.ask(kept), "10 1");
    assert_eq!(upgrade(), Paid::Had);
    // Nor does it take the points from them that they have paid for.
    hotel.store.keep_points(7, "summer", 7, false).unwrap();
    assert_eq!(hotel.ask(kept), "10 1");
    // What was written down before they paid does not take it from them.
    hotel.store.keep_points(7, "summer", 11, false).unwrap();
    assert_eq!(
        (hotel.ask(kept), hotel.ask(credits)),
        ("11 1".into(), "70".into())
    );
}

#[test]
fn how_often_somebody_did_something_can_go_back_but_the_most_cannot() {
    let Some(hotel) = with_a_track() else {
        return;
    };
    for (now, most) in [(3, 5), (0, 0)] {
        let times = Times { now, most };
        hotel
            .store
            .keep_times(7, ("summer", "talk"), times)
            .unwrap();
    }
    let kept = "SELECT CONCAT(progress_count, ' ', peak_count) FROM users_reward_track_tasks \
         WHERE user_id = 7";
    assert_eq!(hotel.ask(kept), "0 5");
}

#[test]
fn a_campaign_starts_and_stops_its_tracks() {
    let Some(hotel) = with_a_track() else {
        return;
    };
    if !hotel.has_column("reward_tracks", "campaign_code") {
        return;
    }
    hotel.run(
        "UPDATE reward_tracks SET campaign_code = 'warm'; \
         INSERT INTO campaign_schedule (code, enabled, starts_at, ends_at) VALUES ('warm', 1, 30, 90);",
    );
    let read = || hotel.store.tracks().unwrap();
    let running = |now| read().into_iter().collect::<Tracks>().running(now).count();
    assert_eq!((running(29), running(30), running(90)), (0, 1, 0));
    // Staff see the times it has of its own, and changing it leaves it in its campaign.
    assert_eq!((read()[0].starts_at, read()[0].ends_at), (0, 0));
    hotel.store.edit_track(&form("summer", 5), 1).unwrap();
    assert_eq!((running(29), running(30)), (0, 1));
    hotel.run("UPDATE campaign_schedule SET enabled = 0;");
    assert_eq!(running(30), 0);
}
