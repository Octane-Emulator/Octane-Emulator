//! What the staff's own window reads and writes.

use octane_server::housekeeping::Sheet;
use octane_server::housekeeping::records::{HousekeepingRecords, RankChange, RankTerm};

use crate::fixture::Fixture;

const NOW: i64 = 1_800_000_000;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, mail, account_created, last_online, ip_register, ip_current, `rank`, credits, auth_ticket)
    VALUES (1, 'Ada', 'old', 'ada@example.com', 50, 60, '10.0.0.1', '10.0.0.9', 1, 30, 'a-ticket'),
           (2, 'Zoe', '', '', 60, 70, '10.0.0.1', '10.0.0.8', 1, 0, ''),
           (3, 'Bo', '', '', 0, 0, '10.0.0.3', '10.0.0.3', 7, 0, '');
INSERT INTO users_settings (user_id, achievement_score, mute_end_timestamp) VALUES (1, 12, 5), (2, 0, 0), (3, 0, 0);
INSERT INTO users_currency (user_id, type, amount) VALUES (1, 0, 40), (1, 5, 2);
INSERT INTO users_badges (user_id, slot_id, badge_code) VALUES (1, 1, 'ACH_A'), (1, 0, 'OLD');
INSERT INTO messenger_friendships (user_one_id, user_two_id) VALUES (1, 2), (2, 1);
INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 1, 'Ada', 'Hall'), (6, 2, 'Zoe', 'Hall of 100%'), (7, 2, 'Zoe', 'Garden');
INSERT INTO bans (id, user_id, ip, machine_id, user_staff_id, timestamp, ban_expire, ban_reason, type)
    VALUES (4, 1, '10.0.0.9', '', 3, 1799999990, 1800000100, 'Rude', 'account'),
           (5, 2, '', '', 3, 100, 200, 'Long ago', 'account');
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

#[test]
fn somebody_is_shown_with_all_there_is_to_know() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let ada = store.citizen(1, NOW).unwrap().unwrap();
    assert_eq!((ada.id, &*ada.name, ada.rank), (1, "Ada", 1));
    assert_eq!(ada.money, [30, 40, 2]);
    assert_eq!((ada.friends, ada.guilds, ada.achievement_score), (1, 0, 12));
    assert_eq!(
        (ada.is_banned, ada.muted_until, ada.may_trade),
        (true, 5, true)
    );
    assert_eq!(ada.badges, [(1, "ACH_A".to_owned())]);
    assert_eq!((ada.joined, ada.last_here), (50, 60));
    assert!(!store.citizen(2, NOW).unwrap().unwrap().is_banned);
    assert_eq!(store.citizen(9, NOW).unwrap(), None);
    let tallies = store.tallies(NOW).unwrap();
    assert_eq!((tallies.users, tallies.rooms, tallies.bans), (3, 3, 1));
}

#[test]
fn every_sheet_has_as_many_columns_as_it_says() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "
INSERT INTO chatlogs_room (room_id, user_from_id, user_to_id, message, timestamp) VALUES (5, 1, 0, 'Hi', 10);
INSERT INTO room_enter_log (room_id, user_id, timestamp, exit_timestamp) VALUES (5, 1, 1799999990, 0);
INSERT INTO namechange_log (user_id, old_name, new_name, timestamp) VALUES (1, 'Adah', 'Ada', 20);
INSERT INTO sanctions (habbo_id, sanction_level, reason, is_muted, mute_duration) VALUES (1, 2, 'Rude', '1', 3);
INSERT INTO housekeeping_user_notes (user_id, author_id, author_name, note, created_at) VALUES (1, 3, 'Bo', 'Watch', 30);
INSERT INTO user_temporary_ranks (user_id, rank_id, previous_rank_id, expires_at, set_by_name) VALUES (1, 5, 1, 90, 'Bo');
INSERT INTO guide_tours (helper_id, noob_id, help_request, recommended, started_at, ended_at) VALUES (1, 2, 'Help', 'yes', 10, 25);
INSERT INTO users_profile_images (user_id, file_name, created_at) VALUES (1, 'a.png', 40);
INSERT INTO wordfilter (`key`, replacement) VALUES ('rude', 'nice');
",
    );
    for (sheet, target, rows) in [
        (Sheet::SaidBy, 1, 1),
        (Sheet::SaidIn, 5, 1),
        (Sheet::VisitsOf, 1, 1),
        (Sheet::VisitsTo, 5, 1),
        (Sheet::Doubles, 1, 1),
        (Sheet::Names, 1, 1),
        (Sheet::Sanctions, 1, 1),
        (Sheet::Punishments, 1, 1),
        (Sheet::Notes, 1, 1),
        (Sheet::TemporaryRank, 1, 1),
        (Sheet::ToursOf, 1, 1),
        (Sheet::Private, 1, 1),
        (Sheet::Bans, 0, 1),
        (Sheet::Guides, 0, 1),
        (Sheet::Pictures, 0, 1),
        (Sheet::Pictures, 1, 0),
        (Sheet::Statistics, 0, 2),
    ] {
        let found = store_sheet(&hotel, sheet, target);
        assert_eq!(found.len(), rows, "{sheet:?}: {found:?}");
        // The rank goes along with what is private, to decide what of it is shown.
        let more = usize::from(sheet == Sheet::Private);
        for row in &found {
            assert_eq!(row.len(), sheet.columns().len() + more, "{sheet:?}");
        }
    }
    let words = store_sheet(&hotel, Sheet::Words, 0);
    assert!(words.iter().any(|row| row[0] == "rude" && row[1] == "nice"));
    let tour = store_sheet(&hotel, Sheet::ToursOf, 1).remove(0);
    assert_eq!(tour, ["25", "helper", "2", "Zoe", "yes", "15", "0", "Help"]);
    let ban = store_sheet(&hotel, Sheet::Bans, 0).remove(0);
    assert_eq!(ban[..4], ["1", "Ada", "account", "Rude"]);
    assert_eq!(ban[7..], ["10.0.0.9", "4"]);
    let counts = store_sheet(&hotel, Sheet::Statistics, 0);
    assert_eq!(counts[0], ["activity", "1799996400", "1"]);
    let nobody = hotel.store.sheet(Sheet::Private, 9, NOW).unwrap();
    assert_eq!(nobody, None);
    assert_eq!(hotel.store.sheet(Sheet::VisitsTo, 9, NOW).unwrap(), None);
}

#[test]
fn whatever_was_done_to_somebody_counts_once() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let count = |user| store_sheet(&hotel, Sheet::Punishments, user);
    // One ban each, whether it is over or not.
    assert_eq!([count(1), count(2), count(3)], [[["1"]], [["1"]], [["0"]]]);
    hotel.run(
        "
INSERT INTO sanctions (habbo_id, sanction_level, reason, is_muted, mute_duration) VALUES (1, 2, 'Rude', '1', 3);
INSERT INTO user_cautions (user_id, staff_id, type, reason, created_at) VALUES (1, 3, 'mute', 'Rude', 30);
INSERT INTO sanctions (habbo_id, reason, trade_locked_until) VALUES (1, 'Scam', 1800000500);
INSERT INTO sanctions (habbo_id, reason) VALUES (3, 'Before there were cautions');
INSERT INTO housekeeping_log (timestamp, actor_id, actor_name, target_type, target_id, action, detail, success)
    VALUES (1, 3, 'Bo', 'user', 1, 'user.mute', '', 1), (2, 3, 'Bo', 'user', 1, 'user.kick', '', 1),
           (3, 3, 'Bo', 'user', 1, 'user.mute', '', 0), (4, 3, 'Bo', 'user', 1, 'user.ban', '', 1),
           (5, 3, 'Bo', 'room', 1, 'user.kick', '', 1), (6, 3, 'Bo', 'user', 1, 'user.view_private', '', 1);
",
    );
    // The ban, the caution that is a sanction too, the lock on trading, and a mute and a kick from the window.
    assert_eq!([count(1), count(2), count(3)], [[["5"]], [["1"]], [["1"]]]);
}

fn store_sheet(hotel: &Fixture, sheet: Sheet, target: i32) -> Vec<Vec<String>> {
    let rows = hotel.store.sheet(sheet, target, NOW);
    rows.unwrap_or_else(|error| panic!("{sheet:?}: {error}"))
        .unwrap()
}

#[test]
fn rooms_are_found_by_how_their_names_begin_and_handed_over() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let mut found = store.rooms_called("Hall", false, 50).unwrap();
    found.sort_unstable();
    assert_eq!(found, [5, 6]);
    assert_eq!(store.rooms_called("Hall", true, 50).unwrap(), [5]);
    assert_eq!(store.rooms_called("H%", false, 50).unwrap(), [0; 0]);
    assert!(store.hand_over_room(5, 2, "Zoe").unwrap());
    assert!(store.hand_over_room(5, 2, "Zoe").unwrap());
    assert!(!store.hand_over_room(9, 2, "Zoe").unwrap());
    assert_eq!(
        hotel.ask("SELECT CONCAT(owner_id, owner_name) FROM rooms WHERE id = 5"),
        "2Zoe"
    );
}

#[test]
fn a_rank_is_kept_with_what_it_was_before() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let mut change = RankChange {
        user: 1,
        rank: 5,
        by: (3, "Bo".to_owned()),
        via: "housekeeping".to_owned(),
        term: Some(RankTerm {
            until: NOW + 60,
            then: 1,
            why: "housekeeping".to_owned(),
        }),
        badges: Some(("ACH_A".to_owned(), "ADM".to_owned())),
        at: NOW,
    };
    let badge = store.set_rank(&change).unwrap().unwrap();
    assert_eq!(badge.code, "ADM");
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(badge_code ORDER BY badge_code) FROM users_badges WHERE user_id = 1"),
        "ADM,OLD"
    );
    assert_eq!(store.rank_to_return_to(1).unwrap(), Some(1));
    assert_eq!(store.ranks_over(NOW).unwrap(), []);
    assert_eq!(store.ranks_over(NOW + 60).unwrap(), [(1, 1)]);
    let audit = "SELECT CONCAT_WS(' ', actor_name, action, target_id, subject, old_value, new_value, via) \
         FROM permission_audit ORDER BY id DESC LIMIT 1";
    assert_eq!(
        hotel.ask(audit),
        "Bo rank_set 1 rank 1 5 temporary housekeeping"
    );
    assert_eq!(store.count_ranked(&[5, 7], 3).unwrap(), 1);

    (change.rank, change.term, change.badges) = (1, None, None);
    change.via = "temporary rank ended".to_owned();
    assert_eq!(store.set_rank(&change).unwrap(), None);
    assert_eq!(store.rank_to_return_to(1).unwrap(), None);
    assert_eq!(
        hotel.ask(audit),
        "Bo rank_set 1 rank 5 1 temporary rank ended"
    );
}

#[test]
fn permissions_are_read_by_rank_and_changed() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "DELETE FROM permission_definitions; DELETE FROM permission_ranks;
INSERT INTO permission_ranks (id, rank_name) VALUES (1, 'User'), (7, 'Boss');
INSERT INTO permission_definitions (permission_key, max_value, comment, rank_1, rank_7) VALUES ('cmd_sit', 2, 'Sits', 1, 1);
",
    );
    let store = &hotel.store;
    store.set_permission("cmd_sit", 7, 2).unwrap();
    let (ranks, permissions) = store.permissions().unwrap();
    assert_eq!(ranks, [(1, "User".to_owned()), (7, "Boss".to_owned())]);
    let sit = permissions.first().unwrap();
    assert_eq!(
        (&*sit.name, &*sit.comment, sit.most),
        ("cmd_sit", "Sits", 2)
    );
    let of = |rank| sit.ranks.iter().find(|it| it.0 == rank).unwrap().1;
    assert_eq!((of(1), of(2), of(7)), (1, 0, 2));
    assert_eq!(store.permission("cmd_sit").unwrap().as_ref(), Some(sit));
    assert_eq!(store.permission("cmd_fly").unwrap(), None);
}

#[test]
fn what_is_done_to_people_is_written_down() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "
INSERT INTO users_subscriptions (user_id, subscription_type, timestamp_start, duration, active)
    VALUES (1, 'HABBO_CLUB', 1799999000, 5000, 1);
",
    );
    let store = &hotel.store;
    assert!(store.set_password(1, "new").unwrap());
    assert!(!store.set_password(9, "new").unwrap());
    assert_eq!(
        hotel.ask("SELECT CONCAT(password, auth_ticket) FROM users WHERE id = 1"),
        "new"
    );
    assert!(store.forbid_trading(1, "Scam", NOW + 60).unwrap());
    assert!(!store.forbid_trading(9, "Scam", NOW + 60).unwrap());
    let club = store.end_club(1, NOW).unwrap();
    assert_eq!(club.until, NOW);
    assert_eq!(store.give_items(1, 12, 3).unwrap(), Ok(()));
    assert_eq!(
        hotel.ask("SELECT COUNT(*) FROM items WHERE user_id = 1 AND item_id = 12 AND room_id = 0"),
        "3"
    );

    assert_eq!(store.banned_by(4, NOW).unwrap(), Some(1));
    assert_eq!(store.banned_by(5, NOW).unwrap(), None);
    assert!(store.revoke_ban(4, NOW).unwrap());
    assert!(!store.revoke_ban(4, NOW).unwrap());

    store.add_note(1, (3, "Bo"), "Watch", NOW).unwrap();
    let note = hotel.ask("SELECT MAX(id) FROM housekeeping_user_notes");
    let note = note.parse().unwrap();
    assert!(!store.drop_note(note, 1, Some(2)).unwrap());
    assert!(store.drop_note(note, 1, Some(3)).unwrap());
}

#[test]
fn words_settings_and_deeds_are_kept() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    store.add_word("polaris-rude", "nice").unwrap();
    store.add_word("polaris-rude", "kind").unwrap();
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(replacement) FROM wordfilter WHERE `key` = 'polaris-rude'"),
        "kind"
    );
    assert!(store.drop_word("polaris-rude").unwrap());
    assert!(!store.drop_word("polaris-rude").unwrap());
    store.coin_word("polaris-rude", "nice", true).unwrap();
    assert!(store.coin_word("polaris-rude", "kind", false).is_err());
    assert_eq!(
        hotel.ask(
            "SELECT CONCAT(replacement, prefix_only) FROM wordfilter WHERE `key` = 'polaris-rude'"
        ),
        "nice1"
    );
    assert!(store.drop_word("polaris-rude").unwrap());
    for value in ["1", "0"] {
        let settings = [("housekeeping.lockdown", value.to_owned())];
        store.keep_settings(&settings).unwrap();
    }
    assert_eq!(
        hotel.ask("SELECT GROUP_CONCAT(value) FROM emulator_settings WHERE `key` = 'housekeeping.lockdown'"),
        "0"
    );
    hotel.run(
        "INSERT INTO housekeeping_log (timestamp, actor_id, actor_name, target_type, target_id, action, detail, success)
    VALUES (10, 3, 'Bo', 'user', 1, 'user.mute', 'minutes=5', 1), (20, 3, 'Bo', 'hotel', 0, 'hotel.alert', '', 0);",
    );
    let lines = store.deeds(5).unwrap();
    assert_eq!((lines[0].deed.at, lines[0].is_done), (20, false));
    assert_eq!(
        (&*lines[1].deed.action, lines[1].is_done),
        ("user.mute", true)
    );
    assert_eq!(store.deeds(1).unwrap().len(), 1);
}
