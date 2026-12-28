//! How rooms are protected from raids, in the database.

use polaris_server::raid::records::RaidRecords as _;
use polaris_server::raid::{Guard, Summary, Trigger};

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
