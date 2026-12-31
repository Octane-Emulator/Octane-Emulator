//! What those who look after the hotel read and write.

use octane_server::moderation::records::{
    Caution, Deed, Log, ModerationRecords, NewBan, Reach, Sanction, Tally,
};
use octane_server::moderation::{Condition, Drawer, Handling, Kind, Penalty, Ticket};
use octane_server::rcon::records::RconRecords;
use octane_server::store::{Caller, Store};

use crate::fixture::Fixture;

const NOW: i64 = 1_800_000_000;

const PEOPLE: &str = "
INSERT INTO users (id, username, password, account_created, ip_register, ip_current, machine_id, `rank`)
    VALUES (1, 'Ada', '', 50, '', '10.0.0.1', 'm1', 1), (2, 'Zoe', '', 60, '', '', 'm1', 1),
           (3, 'Bo', '', 0, '', '', '', 7);
INSERT INTO users_settings (user_id) VALUES (1), (2), (3);
INSERT INTO rooms (id, owner_id, owner_name, name) VALUES (5, 1, 'Ada', 'Five');
";

fn hotel_with_people() -> Option<Fixture> {
    let hotel = Fixture::new()?;
    hotel.run(PEOPLE);
    Some(hotel)
}

fn call(sender: i32, reported: i32) -> Ticket {
    let named = |user| (user, String::new());
    Ticket {
        text: "Help".to_owned(),
        topic: 4,
        room: 5,
        ..Ticket::new(Kind::NORMAL, named(sender), named(reported), NOW)
    }
}

#[test]
fn what_moderators_go_by_is_read_in_order() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "
INSERT INTO support_presets (id, type, preset) VALUES (1, 'user', 'Hi'), (2, 'room', 'All'), (3, 'user', 'Bye');
INSERT INTO support_issue_categories (id, name) VALUES (1, 'Usual'), (2, 'Empty');
INSERT INTO support_issue_presets (id, category, name, message, reminder, ban_for, mute_for)
    VALUES (7, 1, 'Quiet', 'Be quiet', '', 0, 2);
INSERT INTO support_cfh_categories (id, name_internal, name_external) VALUES (1, 'behaviour', '');
INSERT INTO support_cfh_topics (id, category_id, name_internal, action, auto_reply, default_sanction)
    VALUES (4, 1, 'rude', 'auto_ignore', 'Thanks', 7);
INSERT INTO sanction_levels (level, type, hour_length, probation_days) VALUES (1, 'ALERT', 0, 30), (2, 'MUTE', 1, 30);
",
    );
    let manual = hotel.store.manual().unwrap();
    assert_eq!(manual.for_people, ["Hi", "Bye"]);
    assert_eq!(manual.for_rooms, ["All"]);
    let preset = &manual.presets.first().unwrap().under[0];
    assert_eq!((preset.id, preset.mute), (7, 2));
    let topic = &manual.topics.first().unwrap().under[0];
    assert_eq!((topic.id, topic.preset), (4, 7));
    assert_eq!(topic.handling, Handling::Ignore);
    assert_eq!(topic.reply, "Thanks");
    assert_eq!(manual.steps.len(), 2);
}

#[test]
fn a_call_for_help_is_written_down_taken_closed_and_appealed() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let mut ticket = call(1, 2);
    // As long as one gets, with what is written around it. In older databases there is less room.
    ticket.text = "é".repeat(1_525);
    ticket.id = store.file_ticket(&ticket).unwrap();
    assert_eq!(
        hotel.ask("SELECT cfh_send FROM users_settings WHERE user_id = 1"),
        "1"
    );

    let open = store.open_tickets().unwrap();
    let [known] = open.as_slice() else {
        panic!("{open:?}");
    };
    assert_eq!(known.sender, (1, "Ada".to_owned()));
    assert_eq!(known.reported, (2, "Zoe".to_owned()));
    let fits = if Fixture::is_old() { 500 } else { 1_525 };
    assert_eq!(known.text.chars().count(), fits);
    assert_eq!((known.topic, known.room, known.made), (4, 5, NOW));

    ticket.condition = Condition::Picked;
    ticket.moderator = (3, "Bo".to_owned());
    store.set_ticket(&ticket).unwrap();
    let open = store.open_tickets().unwrap();
    assert_eq!(open[0].moderator, (3, "Bo".to_owned()));
    assert_eq!(open[0].condition, Condition::Picked);
    assert!(
        store.appeal(1, ticket.id, NOW).unwrap().is_none(),
        "it is not closed"
    );

    ticket.close(false, NOW + 60);
    store.set_ticket(&ticket).unwrap();
    assert_eq!(store.open_tickets().unwrap().len(), 0);
    assert!(
        store.appeal(2, ticket.id, NOW).unwrap().is_none(),
        "it is not theirs"
    );
    let mut back = store.appeal(1, ticket.id, NOW + 90).unwrap().unwrap();
    assert_eq!((back.condition, back.moderator.0), (Condition::Open, -1));
    assert!(back.is_appealed());
    assert_eq!(back.reported.1, "Zoe");
    assert_eq!(store.open_tickets().unwrap(), [back.clone()]);
    assert!(
        store.appeal(1, ticket.id, NOW + 91).unwrap().is_none(),
        "only once"
    );
    let calls = store.calls_of(1).unwrap();
    let [outcome] = calls.as_slice() else {
        panic!("{calls:?}");
    };
    assert_eq!(outcome.closed, None);
    assert_eq!((outcome.appeal, outcome.appealed), (1, NOW + 90));
    assert_eq!(outcome.reported, "Zoe");

    // One that was closed when it was appealed against is open as well.
    hotel.run("UPDATE support_tickets SET state = 0, mod_id = 3");
    let open = store.open_tickets().unwrap();
    assert_eq!(
        (open[0].condition, open[0].moderator.0),
        (Condition::Open, -1)
    );

    back.close(true, NOW + 120);
    store.set_ticket(&back).unwrap();
    assert_eq!(store.open_tickets().unwrap(), []);
    let outcome = store.calls_of(1).unwrap().remove(0);
    assert_eq!(outcome.closed, Some(NOW + 120));
    assert_eq!(
        (outcome.appeal, outcome.appeal_closed),
        (2, Some(NOW + 120))
    );
}

#[test]
fn what_was_said_is_read_from_around_when_somebody_called() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "
INSERT INTO room_enter_log (room_id, user_id, timestamp, exit_timestamp) VALUES (5, 1, 100, 200), (5, 1, 300, 0);
INSERT INTO chatlogs_room (room_id, user_from_id, user_to_id, message, timestamp)
    VALUES (5, 1, 0, 'one', 110), (5, 2, 0, 'two', 120), (5, 1, 0, 'three', 310);
INSERT INTO chatlogs_private (user_from_id, user_to_id, message, timestamp)
    VALUES (1, 2, 'psst', 110), (2, 1, 'what', 130), (1, 3, 'no', 120);
",
    );
    let store = &hotel.store;
    let said = |log, at| -> Vec<String> {
        let lines = store.log_around(log, at).unwrap();
        lines.into_iter().map(|line| line.text).collect()
    };
    assert_eq!(said(Log::Room(5), 115), ["three", "two", "one"]);
    assert_eq!(said(Log::User(1), 115), ["three", "one"]);
    assert_eq!(said(Log::Letters(2, 1), 115), ["what", "psst"]);
    let texts: Vec<_> = store.room_log(5).unwrap();
    assert_eq!(texts.first().unwrap().text, "three");

    let visits = store.visits_of(1).unwrap();
    let times: Vec<_> = visits
        .iter()
        .map(|visit| (visit.came, visit.left))
        .collect();
    assert_eq!(times, [(300, 0), (100, 200)]);
    let visits = store.said_on_visits(1).unwrap();
    let lines: Vec<_> = visits
        .iter()
        .map(|visit| (visit.came, visit.lines.len()))
        .collect();
    assert_eq!(lines, [(300, 1), (100, 1)]);
}

#[test]
fn what_is_done_to_somebody_is_written_down() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let step = Sanction {
        level: 2,
        counts_until: NOW + 900,
        reason: "Rude".to_owned(),
        is_mute: true,
        muted_until: NOW + 60,
        ..Sanction::default()
    };
    store.sanction(1, &step).unwrap();
    store.lock_trading(1, "Scams", NOW + 500).unwrap();
    let sanctions = store.sanctions_on(1).unwrap();
    let [first, lock] = sanctions.as_slice() else {
        panic!("{sanctions:?}");
    };
    assert_eq!((first.muted_until, first.is_mute), (NOW + 60, true));
    // A lock is no step.
    assert_eq!((lock.level, lock.counts_until), (2, NOW + 900));
    assert_eq!(lock.trade_locked_until, NOW + 500);
    let may_trade = "SELECT can_trade FROM users_settings WHERE user_id = 1";
    assert_eq!(hotel.ask(may_trade), "0");
    store
        .set_sanction(&Sanction {
            trade_locked_until: 0,
            ..lock.clone()
        })
        .unwrap();
    assert_eq!(store.sanctions_on(1).unwrap()[1].trade_locked_until, 0);
    // Whoever has no step yet can be locked too.
    store.lock_trading(2, "Scams", NOW).unwrap();
    assert_eq!(store.sanctions_on(2).unwrap()[0].level, 0);

    store.mute_absent(1, 60, NOW).unwrap();
    store.mute_absent(1, 60, NOW).unwrap();
    let muted = "SELECT mute_end_timestamp FROM users_settings WHERE user_id = 1";
    assert_eq!(hotel.ask(muted), (NOW + 120).to_string());

    store.move_window(1, [1, 2, 3, 4]).unwrap();
    let window = "SELECT modtool_window_height FROM users_settings WHERE user_id = 1";
    assert_eq!(hotel.ask(window), "4");
    store
        .enter(&Deed {
            staff: (3, "Bo".to_owned()),
            action: "modtool.sanction".to_owned(),
            target: "user".to_owned(),
            id: 1,
            label: String::new(),
            detail: "type=MUTE".to_owned(),
            at: NOW,
        })
        .unwrap();
    assert_eq!(
        hotel.ask("SELECT detail FROM housekeeping_log"),
        "type=MUTE"
    );
}

#[test]
fn the_records_on_somebody_say_what_was_done_and_by_whom() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let caution = Caution {
        user: 1,
        staff: 3,
        penalty: Penalty::Mute,
        reason: "Rude".to_owned(),
        hours: 1,
    };
    store.caution(&caution, NOW).unwrap();
    // One from before they were written down one by one.
    store.count_up(1, Tally::Cautions).unwrap();
    let (unknown, cautions) = store.records_on(1, Drawer::Cautions).unwrap();
    assert_eq!(unknown, 1);
    let caution = cautions.first().unwrap();
    assert_eq!((&*caution.staff, &*caution.kind), ("Bo", "MUTE"));
    assert_eq!(caution.ends, NOW + 3600);

    let whom = store.subject(1).unwrap().unwrap();
    assert_eq!((&*whom.name, &*whom.address), ("Ada", "10.0.0.1"));
    store
        .banish(&NewBan {
            whom,
            staff: 3,
            at: NOW,
            until: NOW + 600,
            reason: "Out".to_owned(),
            reach: Reach::Account,
            topic: 4,
        })
        .unwrap();
    let caller = Caller {
        address: "10.0.0.9".parse().unwrap(),
        machine: String::new(),
    };
    let ban = store.ban(1, &caller, NOW).unwrap().unwrap();
    assert_eq!((&*ban.reason, ban.until), ("Out", NOW + 600));
    let (_, bans) = store.records_on(1, Drawer::Bans).unwrap();
    assert_eq!(bans.first().unwrap().staff, "Bo");
    // Zoe plays on the same machine.
    let (_, linked) = store.records_on(2, Drawer::LinkedBans).unwrap();
    assert_eq!(linked.first().unwrap().name, "Ada");
    store.lock_trading(1, "Scams", NOW + 500).unwrap();
    let (_, locks) = store.records_on(1, Drawer::TradeLocks).unwrap();
    assert_eq!(locks.first().unwrap().ends, NOW + 500);

    let dossier = store.dossier(1, NOW).unwrap().unwrap();
    assert_eq!((dossier.bans, dossier.cautions), (1, 2));
    assert_eq!(dossier.trade_locked_until, NOW + 500);
    assert_eq!(dossier.last_penalty, NOW);
    assert_eq!(store.dossier(2, NOW).unwrap().unwrap().linked_bans, 1);
    assert!(store.dossier(99, NOW).unwrap().is_none());
    assert!(store.subject(99).unwrap().is_none());
}

#[test]
fn somebody_is_asked_about_by_name() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    hotel.run(
        "
UPDATE users SET motto = 'Hey', credits = 12, mail = 'a@b', ip_register = '10.0.0.9' WHERE id = 1;
UPDATE users SET ip_current = '10.0.0.1', last_online = 70 WHERE id = 2;
UPDATE users SET ip_register = '10.0.0.9' WHERE id = 3;
INSERT INTO users_currency (user_id, type, amount) VALUES (1, 5, 3), (1, 0, 4);
INSERT INTO namechange_log (user_id, old_name, new_name, timestamp)
    VALUES (1, 'A', 'B', 1), (1, 'B', 'C', 2), (1, 'C', 'D', 3), (1, 'D', 'Ada', 4);
",
    );
    let store = &hotel.store;
    let whom = store.subject_called("Ada").unwrap().unwrap();
    assert_eq!((whom.user, whom.address.as_str()), (1, "10.0.0.1"));
    assert!(store.subject_called("Nobody").unwrap().is_none());
    assert!(store.portrait("Nobody", NOW).unwrap().is_none());

    let ban = NewBan {
        whom,
        staff: 3,
        at: NOW,
        until: NOW + 600,
        reason: "Rude ".to_owned(),
        reach: Reach::Account,
        topic: -1,
    };
    store.banish(&ban).unwrap();
    let told = store.portrait("Ada", NOW).unwrap().unwrap();
    assert_eq!((told.user, told.credits, told.bans), (1, 12, 1));
    assert_eq!((told.motto.as_str(), told.mail.as_str()), ("Hey", "a@b"));
    assert_eq!(told.money, [(0, 4), (5, 3)]);
    let names: Vec<&str> = told.names.iter().map(|(_, name)| name.as_str()).collect();
    assert_eq!(names, ["Ada", "D", "C"]);
    let others: Vec<(i32, i64)> = told.others.iter().map(|o| (o.user, o.last_here)).collect();
    assert_eq!(others.first(), Some(&(2, 70)));
    assert_eq!(others.len(), 2);
    let kept_out = told.ban.unwrap();
    assert_eq!((kept_out.reach.as_str(), kept_out.staff), ("account", 3));
    assert_eq!((kept_out.reason.as_str(), kept_out.topic), ("Rude ", -1));

    // Bo has banned Ada, and is of rank 7: somebody of rank 6 cannot lift that.
    assert!(!store.lift_bans("Ada", (2, 6), "unbanned", NOW).unwrap());
    assert!(store.lift_bans("Ada", (3, 6), "unbanned", NOW).unwrap());
    assert!(!store.lift_bans("Ada", (3, 6), "unbanned", NOW).unwrap());
    let told = store.portrait("Ada", NOW + 1).unwrap().unwrap();
    assert!(told.ban.is_none());
    let (_, bans) = store.records_on(1, Drawer::Bans).unwrap();
    assert_eq!(bans.first().unwrap().reason, "unbanned: Rude ");
}

#[test]
fn a_ban_is_lifted_however_long_its_reason_is() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let ban = NewBan {
        whom: store.subject(1).unwrap().unwrap(),
        staff: 3,
        at: NOW,
        until: NOW + 600,
        reason: "é".repeat(500),
        reach: Reach::Account,
        topic: 0,
    };
    store.banish(&ban).unwrap();
    assert!(store.lift_bans("Ada", (3, 7), "unbanned", NOW).unwrap());
    let (_, bans) = store.records_on(1, Drawer::Bans).unwrap();
    let reason = format!("unbanned: {}", "é".repeat(190));
    assert_eq!(bans.first().unwrap().reason, reason);
}

#[test]
fn whoever_may_speak_again_is_not_muted_when_they_come_in_next() {
    let Some(hotel) = hotel_with_people() else {
        return;
    };
    let store = &hotel.store;
    let mute = Sanction {
        level: 2,
        reason: "Rude".to_owned(),
        is_mute: true,
        muted_until: NOW + 600,
        ..Sanction::default()
    };
    let left = |user: i32| {
        let sanctions = store.sanctions_on(user).unwrap();
        let last = sanctions.last().unwrap();
        (last.is_mute, last.muted_until)
    };
    for user in [1, 2] {
        store.sanction(user, &mute).unwrap();
        store.mute(user, NOW + 600).unwrap();
    }
    assert_eq!(left(1), (true, NOW + 600), "it is still running");
    store.mute(1, 0).unwrap();
    assert_eq!(left(1), (true, 0));
    assert_eq!(left(2), (true, NOW + 600), "nobody else is");
    assert!(store.mute_until(2, 0).unwrap());
    assert_eq!(left(2), (true, 0));
}
