//! What people can become, and what they get for it.

use polaris_server::club::{Bill, Club, Joining, Limits};
use polaris_server::lending::Allotment;
use polaris_server::purse::Currency;
use polaris_server::store::Store as _;
use polaris_server::talent::{Climb, Track};

use super::fixture::Fixture;

const TALENTS: &str = "
INSERT INTO users (id, username, password, mail, account_created, ip_register, ip_current, machine_id, credits) VALUES
    (7, 'ada', '', '', 1, '', '', '', 100);
INSERT INTO users_settings (user_id) VALUES (7);
INSERT INTO items_base (id, item_name, public_name, interaction_type) VALUES (90, 'chair', '', 'default');
INSERT INTO users_badges (user_id, slot_id, badge_code) VALUES (7, 0, 'HAD');
INSERT INTO achievements_talents
    (type, level, achievement_ids, achievement_levels, reward_furni, reward_perks, reward_badges, reward_hc_days)
VALUES
    ('citizenship', 1, '4,Walk', '1,2', '90', 'TRADE', 'HAD,NEW', 7), ('helper', 0, '', '', '', '', '', 0);
";

const NOW: i64 = 1_800_000_000;

fn climb(track: Track, from: i32, to: i32) -> Climb {
    Climb {
        user: 7,
        track,
        from,
        to,
        lets_trade: false,
        furniture: Vec::new(),
        badges: Vec::new(),
        joining: None,
    }
}

fn free_week() -> Joining {
    Joining {
        user: 7,
        payer: 7,
        club: Club::Habbo,
        bill: Bill {
            days: 7,
            seconds: 7 * 86_400,
            credits: 0,
            points: 0,
            currency: Currency::CREDITS,
        },
        is_spared: (true, true),
        limits: Some(Limits {
            friends: 900,
            rooms: 90,
        }),
        allotment: Allotment::default(),
        counts_from: NOW,
        now: NOW,
    }
}

#[test]
fn what_people_can_become_is_read_lowest_level_first() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run("DELETE FROM achievements_talents");
    hotel.run(TALENTS);
    let levels = hotel.store.talents().unwrap();
    let read: Vec<_> = levels
        .iter()
        .map(|level| (level.track.as_str(), level.level, level.club_days))
        .collect();
    assert_eq!(read, [("helper", 0, 0), ("citizenship", 1, 7)]);
    let citizen = &levels[1];
    assert_eq!(
        [&citizen.achievements, &citizen.levels, &citizen.furniture],
        ["4,Walk", "1,2", "90"]
    );
    assert_eq!([&citizen.perks, &citizen.badges], ["TRADE", "HAD,NEW"]);
}

#[test]
fn somebody_is_rewarded_once_for_a_level() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(TALENTS);
    let to_citizen = Climb {
        lets_trade: true,
        furniture: vec![90, 90],
        badges: vec!["HAD".to_owned(), " ".to_owned(), "NEW".to_owned()],
        joining: Some(free_week()),
        ..climb(Track::Citizenship, -1, 1)
    };
    let rewards = hotel.store.climb(&to_citizen).unwrap().unwrap();
    assert_eq!(rewards.furniture.len(), 2);
    let badges: Vec<_> = rewards.badges.iter().map(|badge| &badge.code).collect();
    assert_eq!(badges, ["NEW"]);
    let (membership, is_new) = rewards.club.unwrap();
    assert_eq!((membership.until, is_new), (NOW + 7 * 86_400, true));

    assert_eq!(hotel.store.climb(&to_citizen).unwrap(), None);
    let to_helper = climb(Track::Helper, -1, 2);
    assert!(hotel.store.climb(&to_helper).unwrap().is_some());

    let all = "SELECT CONCAT_WS(' ', talent_track_citizenship_level, talent_track_helpers_level, perk_trade, max_friends, \
             (SELECT COUNT(*) FROM items WHERE user_id = 7), (SELECT COUNT(*) FROM users_badges WHERE user_id = 7), \
             (SELECT COUNT(*) FROM users_subscriptions WHERE user_id = 7)) \
         FROM users_settings WHERE user_id = 7";
    assert_eq!(hotel.ask(all), "1 2 1 900 2 2 1");
}

#[test]
fn nobody_is_at_a_level_whose_reward_they_cannot_be_given() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    hotel.run(TALENTS);
    let too_much = Climb {
        // Longer than a badge can be.
        badges: vec!["NEW".to_owned(), "X".repeat(5_000)],
        ..climb(Track::Citizenship, -1, 1)
    };
    assert!(hotel.store.climb(&too_much).is_err());
    let all = "SELECT CONCAT_WS(' ', talent_track_citizenship_level, \
             (SELECT COUNT(*) FROM users_badges WHERE user_id = 7)) \
         FROM users_settings WHERE user_id = 7";
    assert_eq!(hotel.ask(all), "-1 1");
}
