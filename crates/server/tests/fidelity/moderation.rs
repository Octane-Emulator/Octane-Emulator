//! What moderators are told, and those who call for them, as the emulator tells it.

use polaris_protocol::{Packet, WriteError};
use polaris_server::account::{Grant, Rank};
use polaris_server::command::packet::alert;
use polaris_server::moderation::packet::{self, Clock, Scene, Verdict};
use polaris_server::moderation::records::Sanction;
use polaris_server::moderation::{
    Condition, Dossier, Drawer, Handbook, Handling, Heading, Kind, Line, Manual, Measure, Outcome,
    Preset, Record, Step, Ticket, Topic, Visit,
};
use polaris_server::sample;

const NOW: i64 = 1_790_000_000;
const CLOCK: Clock<'_> = Clock {
    now: NOW,
    timezone: "Europe/Amsterdam",
};
const KINDS: [i32; 6] = [1, 3, 6, 7, 11, 14];

fn user(id: i32) -> (i32, String) {
    (id, format!("user-{id}"))
}

fn book() -> Handbook {
    let preset = |i: i32| Preset {
        id: i,
        name: format!("Preset {i}"),
        message: if i == 6 {
            String::new()
        } else {
            format!("Text {i}")
        },
        ban: if i % 3 == 0 { i } else { 0 },
        mute: if i % 2 == 0 { i * 2 } else { 0 },
    };
    let mut topics: Vec<Heading<Topic>> = Vec::new();
    for i in 1..=60 {
        let id = i % 9 * 5;
        if !topics.iter().any(|heading| heading.id == id) {
            topics.push(Heading {
                id,
                name: format!("topics-{id}"),
                under: Vec::new(),
            });
        }
        let heading = topics.iter_mut().find(|heading| heading.id == id).unwrap();
        heading.under.push(Topic {
            id: i * 3,
            name: format!("topic-{i}"),
            handling: Handling::named(match i % 3 {
                0 => "mods",
                1 => "auto_ignore",
                _ => "auto_reply",
            }),
            reply: format!("Reply {i}"),
            preset: i % 8,
        });
    }
    let steps = [
        ("ALERT", 0),
        ("MUTE", 1),
        ("BAN", 18),
        ("BAN", 168),
        ("MUTE", 0),
    ];
    Handbook::new(Manual {
        for_people: (1..=40)
            .map(|i| format!("Please, user {}", i * 37))
            .collect(),
        for_rooms: (1..=40)
            .filter(|i| i % 3 == 0)
            .map(|i| format!("Dear room é {i}"))
            .collect(),
        presets: (1..=30)
            .map(|i| Heading {
                id: i * i,
                name: format!("Heading {i}"),
                under: if i == 1 {
                    (1..=6).map(preset).collect()
                } else {
                    Vec::new()
                },
            })
            .collect(),
        topics,
        steps: steps
            .iter()
            .zip(1..)
            .map(|(&(kind, hours), level)| Step {
                level,
                kind: kind.to_owned(),
                hours,
                probation: 29 + level,
            })
            .collect(),
    })
}

fn ticket(id: i32, condition: Condition, kind: i32, ago: i64, moderator: i32) -> Ticket {
    Ticket {
        id,
        condition,
        topic: id % 7,
        moderator: if moderator > 0 {
            user(moderator)
        } else {
            (0, String::new())
        },
        room: if id % 3 == 0 { 0 } else { 5 },
        text: format!("Help é {id}"),
        guild: 3,
        thread: 10,
        post: 101,
        ..Ticket::new(Kind(kind), user(id + 1), user(id + 2), NOW - ago)
    }
}

fn numbered(id: i32) -> Ticket {
    let condition = match (id % 5, id % 2) {
        (0, _) => Condition::Closed,
        (_, 0) => Condition::Open,
        _ => Condition::Picked,
    };
    let kind = KINDS[usize::try_from(id % 6).unwrap()];
    let moderator = if id % 2 == 1 { 8 } else { 0 };
    ticket(
        id,
        condition,
        kind,
        i64::from(id * 7919 % 90_000),
        moderator,
    )
}

fn lines(count: i32) -> Vec<Line> {
    let lines = (0..count).map(|i| {
        let (user, name) = user(7 + i % 2);
        Line {
            at: NOW - 200_000 - i64::from(i) * 86_000,
            user,
            name,
            text: format!("line {i}"),
            is_marked: i == 1,
        }
    });
    lines.collect()
}

/// Lines as they are in the log, where none is marked.
fn logged(count: i32) -> Vec<Line> {
    let mut lines = lines(count);
    for line in &mut lines {
        line.is_marked = false;
    }
    lines
}

fn holding(mask: i32) -> Rank {
    let mut rank = sample::account(7).rank;
    rank.permissions.clear();
    let all = [
        "acc_modtool_ticket_q",
        "acc_modtool_user_logs",
        "acc_modtool_user_alert",
        "acc_modtool_user_kick",
        "acc_modtool_user_ban",
        "acc_modtool_room_info",
        "acc_modtool_room_logs",
    ];
    for (i, name) in all.into_iter().enumerate() {
        if mask >> i & 1 == 1 {
            rank.permissions.insert(name.to_owned(), Grant::Held);
        }
    }
    rank
}

fn evidence(kind: i32, form: i32) -> Result<Packet, WriteError> {
    let mut ticket = ticket(1, Condition::Picked, kind, 60, 8);
    if kind == 11 && form == 0 {
        ticket.post = -1;
    }
    let scene = Scene {
        room_name: "Room é",
        room_guild: 3,
        place: (kind == 11 && form == 2).then_some(4),
    };
    packet::evidence(&ticket, &lines(form * 2), scene, CLOCK)
}

fn standing(book: &Handbook, level: i32, ends: i64, form: i32) -> Result<Packet, WriteError> {
    let mut sanctions = Vec::new();
    if form > 1 {
        sanctions.push(Sanction {
            id: 1,
            level: 1,
            counts_until: if form == 2 { 0 } else { NOW - 5 },
            ..Sanction::default()
        });
    }
    sanctions.push(Sanction {
        id: 2,
        level,
        counts_until: if ends == -900 && form == 1 {
            0
        } else {
            NOW + ends
        },
        reason: if form == 0 { "" } else { "Why" }.to_owned(),
        trade_locked_until: if form == 0 { 0 } else { NOW + 7_000_000 },
        is_mute: form == 3,
        muted_until: 0,
    });
    packet::standing(book, &sanctions, CLOCK)
}

fn dossier(i: i64) -> Result<Packet, WriteError> {
    let small = i32::try_from(i).unwrap();
    let unless = |is_none: bool, at: i64| if is_none { 0 } else { at };
    let dossier = Dossier {
        user: 7,
        name: "user-7".to_owned(),
        figure: "hd-1".to_owned(),
        joined: NOW - 100_000 * i,
        last_here: NOW - 3000,
        is_here: i % 2 == 1,
        calls: small,
        abusive_calls: 1,
        cautions: 2,
        bans: small,
        trade_locks: 3,
        trade_locked_until: unless(i % 3 == 0, NOW + 90_000),
        last_purchase: unless(i % 2 == 0, NOW - 500),
        linked_bans: small * 2,
        mail: "a@example.com".to_owned(),
        rank: 4,
        last_penalty: unless(i % 4 == 0, NOW - i * 5000),
    };
    packet::dossier(&dossier, "Guide", i > 5, CLOCK)
}

fn calls(count: i32) -> Result<Packet, WriteError> {
    let calls: Vec<Outcome> = (0..count)
        .map(|i| Outcome {
            id: i + 1,
            made: NOW - 900 * i64::from(i),
            text: format!("Text {i}"),
            topic: i,
            reported: format!("user-{i}"),
            closed: (i % 2 == 0).then_some(NOW),
            is_acted_on: i % 3 == 0,
            is_automatic: i == 4,
            appeal: i % 4,
            appealed: if i % 4 > 0 { NOW - 5 } else { 0 },
            appeal_closed: (i % 4 > 1).then_some(NOW - 3),
        })
        .collect();
    packet::calls(&calls)
}

fn room(form: i32) -> Result<Packet, WriteError> {
    let mut room = sample::room(5);
    "Room é".clone_into(&mut room.name);
    "About it".clone_into(&mut room.description);
    room.owner_id = 8;
    "user-8".clone_into(&mut room.owner_name);
    let tags: &[&str] = match form {
        0 => &[],
        1 => &["one", "two"],
        _ => &["one"],
    };
    room.tags = tags.iter().map(|&tag| tag.to_owned()).collect();
    packet::room(&room, form, form % 2 == 1)
}

fn records(drawer: i32) -> Result<Packet, WriteError> {
    let count = if drawer == 0 { 0 } else { 3 };
    let records: Vec<Record> = (0..count)
        .map(|i| Record {
            at: NOW - i,
            name: format!("user-{i}"),
            staff: "user-8".to_owned(),
            kind: "BAN".to_owned(),
            reason: format!("Why {i}"),
            ends: i * 500,
        })
        .collect();
    packet::records(7, Drawer::numbered(drawer).unwrap(), drawer * 2, &records)
}

fn visits(count: i32) -> Vec<Visit> {
    let visits = (0..count).map(|i| Visit {
        room: 5 + i,
        name: format!("Room {i}"),
        came: NOW - i64::from(i) * 50_000,
        left: 0,
        lines: logged(i + 1),
    });
    visits.collect()
}

fn ours(book: &Handbook, what: &str) -> Result<Packet, WriteError> {
    let (what, rest) = what.split_once('/').unwrap_or((what, ""));
    let numbers: Vec<i32> = rest.split('/').filter_map(|n| n.parse().ok()).collect();
    match (what, numbers.as_slice()) {
        ("topics", _) => packet::topics(book),
        ("tool", &[mask]) => {
            // The emulator leaves out what is closed; here nothing closed is kept.
            let tickets: Vec<Ticket> = (1..=230)
                .map(numbered)
                .filter(|ticket| ticket.condition != Condition::Closed)
                .collect();
            packet::tool(book, &tickets, (&holding(mask), false), NOW)
        }
        ("ticket", &[id]) => packet::ticket(&numbered(id), NOW),
        ("picked", &[id]) => packet::picked_by_another(&numbered(id)),
        ("age", &[ago]) => packet::ticket(&ticket(1, Condition::Open, 1, ago.into(), 0), NOW),
        ("gone", &[id]) => packet::ticket_gone(id),
        ("window", _) => packet::window([-1, 20, 300, 400]),
        ("due", &[level, topic]) => {
            let level = (level >= 0).then_some(level);
            packet::due(4, -1, &Measure::due(book, book.topic(topic), level))
        }
        ("result", &[done]) => packet::result(7, done == 1),
        ("closed", &[0]) => packet::closed(Verdict::Handled),
        ("closed", &[1]) => packet::closed(Verdict::Useless),
        ("closed", _) => packet::closed(Verdict::Abusive),
        ("message", _) => packet::message("Behave é"),
        ("caution", _) => packet::caution("Behave", "https://example.com/rules"),
        ("answer", _) => packet::answer("Here I am"),
        ("taken", _) => packet::call_taken("Thanks"),
        ("open", &[0]) => packet::open_calls(&[]),
        ("open", _) => packet::open_calls(&[&numbered(1), &numbered(2)]),
        ("withdrawn", _) => packet::calls_withdrawn(),
        ("unheard", _) => packet::not_listened_to(),
        ("mayreport", _) => packet::may_report(),
        ("room", &[form]) => room(form),
        ("roomlog", &[count]) => packet::room_log((5, "Room é"), &logged(count), CLOCK),
        ("userlog", &[count]) => packet::user_log((7, "user-7"), &visits(count), CLOCK),
        ("visits", &[count]) => packet::visits((7, "user-7"), &visits(count), CLOCK.timezone),
        ("evidence", &[kind, form]) => evidence(kind, form),
        ("dossier", &[i]) => dossier(i.into()),
        ("records", &[drawer]) => records(drawer),
        ("standing", &[level, ends, form]) => standing(book, level, ends.into(), form),
        ("standing", _) => packet::standing(book, &[], CLOCK),
        ("calls", &[count]) => calls(count),
        _ => alert(&format!("nobody knows {what}")),
    }
}

#[test]
#[ignore = "the emulator's answers are not beside the others yet"]
fn moderators_are_told_what_the_emulator_tells_them() {
    let path = std::env::var("POLARIS_WATCH_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/watch.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let book = book();
    let mut compared = 0;
    let mut wrong = Vec::new();
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, theirs) = line.split_once('\t').unwrap();
        let ours = ours(&book, what).unwrap();
        let ours = ours.frame().iter();
        let ours = ours.fold(String::new(), |hex, b| format!("{hex}{b:02x}"));
        if ours != theirs {
            wrong.push(format!("{what}\n ours   {ours}\n theirs {theirs}"));
        }
        compared += 1;
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(compared > 280, "only {compared}");
}
