//! What there is to achieve, how far people are, and what they get for it.

use octane_server::achievement::{Achievement, Achievements, Due, Step, Worn};
use octane_server::purse::Currency;
use octane_server::store::Store as _;

use super::fixture::Fixture;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, mail, account_created, ip_register, ip_current, machine_id, credits) VALUES
    (7, 'ada', '', '', 1, '', '', '', 100), (8, 'bob', '', '', 1, '', '', '', 0);
INSERT INTO users_settings (user_id, achievement_score) VALUES (7, 40), (8, 0);
INSERT INTO achievements (id, name, category, level, reward_amount, reward_type, points, progress_needed) VALUES
    (20, 'Walk', 'explore', 1, 10, 0, 5, 2),
    (21, 'Walk', 'explore', 2, 20, -1, NULL, 5),
    (22, 'Walk', 'explore', 3, 30, 5, 15, 9),
    (30, 'WalkFar', 'room_builder', 1, 0, 0, 1, 1);
";

const BADGES: &str = "SELECT COALESCE(GROUP_CONCAT(id, ':', badge_code, ':', slot_id ORDER BY id), '') \
     FROM users_badges WHERE user_id = 7";
const PROGRESS: &str = "SELECT CAST(progress AS CHAR) FROM users_achievements WHERE user_id = 7";
const WAITING: &str = "SELECT CAST(amount AS CHAR) FROM users_achievements_queue WHERE user_id = 7";

fn walking(hotel: &Fixture) -> Achievement {
    let all: Achievements = hotel.store.achievements().unwrap().into_iter().collect();
    Achievement::clone(all.named("Walk").unwrap())
}

#[test]
fn what_there_is_to_achieve_is_read_with_all_its_levels() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    let all = hotel.store.achievements().unwrap();
    let names: Vec<_> = all.iter().map(|one| (one.id, one.name.as_str())).collect();
    assert_eq!(names, [(20, "Walk"), (30, "WalkFar")]);
    let walking = walking(&hotel);
    let levels = walking.levels.values();
    let levels: Vec<_> = levels.map(|level| (level.needed, level.points)).collect();
    assert_eq!(levels, [(2, 5), (5, 0), (9, 15)]);
    assert_eq!((walking.category.as_str(), walking.state), ("explore", 1));
}

#[test]
fn somebody_who_gets_further_is_paid_and_has_one_badge() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    // What is theirs already of it, the last at the place where they wear it, and one of something else.
    hotel.run(
        "INSERT INTO users_badges (id, user_id, slot_id, badge_code) VALUES
             (1, 7, 0, 'ach_walk1'), (2, 7, 3, 'ACH_Walk2'), (3, 7, 1, 'ACH_WalkFar1'), (4, 8, 0, 'ACH_Walk2');",
    );
    let walking = walking(&hotel);
    let walk = |step| hotel.store.achieve(7, &walking, Due::Now(step)).unwrap();

    let first = walk(Step::By(1)).unwrap();
    assert_eq!((first.progress, first.levels.len()), (1, 0));
    assert!(first.honours.is_none());

    let far = walk(Step::By(5)).unwrap();
    assert_eq!((far.progress, far.levels.len()), (6, 2));
    let paid: Vec<_> = far
        .paid
        .iter()
        .map(|(of, amount, line)| (*of, *amount, line.after))
        .collect();
    assert_eq!(
        paid,
        [(Currency::DUCKETS, 10, 10), (Currency::CREDITS, 20, 120)]
    );
    let (score, badge) = far.honours.unwrap();
    assert_eq!(
        (score, badge.id, badge.code.as_str(), badge.owners),
        (45, 1, "ACH_Walk2", 2)
    );
    let worn = |slot, code: &str, owners| Worn {
        slot,
        code: code.to_owned(),
        owners,
    };
    assert_eq!(
        badge.worn,
        [worn(1, "ACH_WalkFar1", 1), worn(3, "ACH_Walk2", 2)]
    );
    assert_eq!(hotel.ask(BADGES), "1:ACH_Walk2:3,3:ACH_WalkFar1:1");

    assert!(walk(Step::UpTo(6)).is_none(), "they are that far");
    let last = walk(Step::UpTo(50)).unwrap();
    assert_eq!((last.progress, last.honours.unwrap().0), (50, 60));
    assert!(walk(Step::By(1)).is_none(), "there is nothing left");
    assert_eq!(hotel.ask(PROGRESS), "50");
}

#[test]
fn a_level_is_paid_once_and_nobody_loses_a_higher_badge() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    let walking = walking(&hotel);
    let walk = || {
        hotel
            .store
            .achieve(7, &walking, Due::Now(Step::By(2)))
            .unwrap()
            .unwrap()
    };
    assert_eq!(walk().paid.len(), 1);
    hotel.run(
        "DELETE FROM users_achievements;
         UPDATE users_badges SET badge_code = 'ACH_Walk3';",
    );
    let again = walk();
    assert_eq!((again.progress, again.paid.len()), (2, 0));
    let (score, badge) = again.honours.unwrap();
    assert_eq!((score, badge.code.as_str()), (50, "ACH_Walk3"));
}

#[test]
fn what_cannot_be_paid_does_not_count() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    hotel.run("UPDATE users SET credits = 2147483647;");
    let walking = walking(&hotel);
    let came_to = hotel
        .store
        .achieve(7, &walking, Due::Now(Step::By(5)))
        .unwrap();
    assert!(came_to.is_none());
    assert_eq!(
        hotel.ask("SELECT CAST(COUNT(*) AS CHAR) FROM users_achievements"),
        "0"
    );
    assert_eq!(hotel.ask(BADGES), "");
}

#[test]
fn somebody_with_all_the_points_there_can_be_still_gets_to_a_level() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    hotel.run("UPDATE users_settings SET achievement_score = 2147483645 WHERE user_id = 7");
    let walking = walking(&hotel);
    let walked = hotel.store.achieve(7, &walking, Due::Now(Step::By(2)));
    let walked = walked.unwrap().unwrap();
    assert_eq!(walked.honours.unwrap().0, i32::MAX);
    assert_eq!(hotel.ask(PROGRESS), "2");
    let badge = "SELECT badge_code FROM users_badges WHERE user_id = 7";
    assert_eq!(hotel.ask(badge), "ACH_Walk1");
}

#[test]
fn what_is_done_for_somebody_who_is_away_waits_for_them() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(PEOPLE);
    let walking = walking(&hotel);
    let store = &hotel.store;
    store.put_by(7, &walking, Step::By(0)).unwrap();
    store.put_by(7, &walking, Step::By(1)).unwrap();
    store.put_by(7, &walking, Step::By(2)).unwrap();
    assert_eq!(hotel.ask(WAITING), "3");
    // What is counted anew each time waits once.
    store.put_by(7, &walking, Step::UpTo(4)).unwrap();
    store.put_by(7, &walking, Step::UpTo(4)).unwrap();
    assert_eq!(hotel.ask(WAITING), "4");
    let came_to = store.achieve(7, &walking, Due::Waiting).unwrap().unwrap();
    assert_eq!((came_to.progress, came_to.levels.len()), (4, 1));
    assert_eq!(hotel.ask(WAITING), "0");
    assert!(store.achieve(7, &walking, Due::Waiting).unwrap().is_none());
    store.put_by(7, &walking, Step::UpTo(4)).unwrap();
    assert_eq!(hotel.ask(WAITING), "0");
    assert!(
        store
            .achieve(99, &walking, Due::Now(Step::By(1)))
            .unwrap()
            .is_none()
    );
}
