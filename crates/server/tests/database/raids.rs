//! How rooms are protected from raids and whether they show videos, in the database.

use polaris_server::cinema::records::CinemaRecords as _;
use polaris_server::raid::records::RaidRecords as _;
use polaris_server::raid::{Guard, Summary, Trigger};
use polaris_server::store::Store as _;

use super::Fixture;

#[test]
fn a_room_is_protected_as_it_was_set() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    assert_eq!(hotel.store.guard_of(4).unwrap(), (Guard::default(), 0));
    let guard = Guard {
        is_on: true,
        sensitivity: 2,
        bans: true,
        bans_for: 604_800,
        keeps_out: true,
        keeps_out_for: 300,
        keeps_out_from: 0,
    };
    for guard in [Guard::default(), guard] {
        hotel.store.protect(4, &guard, 9).unwrap();
        assert_eq!(hotel.store.guard_of(4).unwrap(), (guard, 0));
    }
    hotel.run("UPDATE room_raid_protection SET ban_duration = 7;");
    assert_eq!(hotel.store.guard_of(4).unwrap(), (Guard::default(), 0));
}

#[test]
fn a_raid_is_written_down_when_it_begins_and_when_it_ends() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let guard = Guard::default();
    let begins = |by, now| hotel.store.raid_begins(4, &guard, by, now).unwrap();
    let first = begins(Trigger::Entry, 100);
    let second = begins(Trigger::Chat, 200);
    assert_ne!(first, second);
    assert_eq!(hotel.store.guard_of(4).unwrap(), (guard, 200));
    let summary = Summary {
        ended: 321_999,
        participants: 12,
        shown_out: 3,
        kept_out: 4,
    };
    hotel.store.raid_ends(second, &summary).unwrap();
    let kept = "SELECT CONCAT_WS(',', trigger_type, protection_enabled, sensitivity, action_type, \
        started_at, ended_at, participants, actioned_users, blocked_entries) \
        FROM room_raid_incidents ORDER BY id DESC LIMIT 1";
    assert_eq!(hotel.ask(kept), "chat,0,1,0,200,321,12,3,4");
}

#[test]
fn a_room_shows_videos_once_its_owner_wants_that() {
    let Some(hotel) = Fixture::new() else {
        return;
    };
    let shows = |room| {
        let found = hotel.store.room(room, 1, 0).unwrap();
        found.unwrap().0.shows_videos
    };
    hotel.run("INSERT INTO room_models (name, door_x, door_y, door_dir, heightmap, public_items, club_only) VALUES ('model_a', 0, 0, 2, 'xx', '', '0');\n INSERT INTO rooms (id, owner_id, owner_name, name, model) VALUES (1, 1, 'Ada', 'one', 'model_a');");
    hotel.store.open_cinema(1, true).unwrap();
    assert!(shows(1));
    hotel.store.open_cinema(1, false).unwrap();
    assert!(!shows(1));
}
