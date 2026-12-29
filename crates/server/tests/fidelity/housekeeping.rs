//! What the staff's own window is told, as the emulator tells it.

use octane_protocol::{Packet, WriteError};
use octane_server::account::{Grant, Rank};
use octane_server::housekeeping::{
    Bustle, Citizen, HIDES_MAIL, LogLine, Maintenance, Premises, Tallies, packet,
};
use octane_server::moderation::records::Deed;
use octane_server::room::Access;
use octane_server::sample;

const NOW: i64 = 1_790_000_000;
const MAILS: [&str; 8] = [
    "",
    "a@b.nl",
    "ada@example.com",
    "nobody",
    "@x",
    "é@example.com",
    "ab@",
    "a.b.c@d.e.f",
];
const ADDRESSES: [&str; 9] = [
    "",
    "10.1.2.3",
    "::1",
    "2001:db8:1:2:3:4:5:6",
    "10.1",
    "localhost",
    "::ffff:1.2.3.4",
    "10.1.2.",
    "1:2",
];
const DOORS: [Access; 4] = [
    Access::Open,
    Access::Doorbell,
    Access::Password,
    Access::Invisible,
];
const TAGS: [&[&str]; 4] = [&[], &["cosy"], &["cosy", "é"], &[" a ", " ", "b"]];

/// One of these, over and over.
fn of<T: Copy>(all: &[T], i: i32) -> T {
    *all.iter().cycle().nth(i.try_into().unwrap()).unwrap()
}

fn user(i: i32) -> Result<Packet, WriteError> {
    let mut rank = Rank {
        id: i % 7 + 1,
        name: format!("Rank {}", i % 7 + 1),
        ..Rank::default()
    };
    if i % 7 == 6 {
        rank.permissions.insert(HIDES_MAIL.to_owned(), Grant::Held);
    }
    let later = |is_so| if is_so { NOW + 9999 } else { 5 };
    let them = Citizen {
        id: i + 1,
        name: format!("user-{}", i + 1),
        motto: if i % 2 == 0 { "" } else { "Hé" }.to_owned(),
        figure: "hd-180-1".to_owned(),
        rank: rank.id,
        is_here: i % 2 == 1,
        last_here: i64::from(i) * 100,
        money: [i * 7, i * 5, i * 3],
        mail: of(&MAILS, i).to_owned(),
        address: of(&ADDRESSES, i).to_owned(),
        is_banned: i % 6 == 0,
        muted_until: later(i % 3 == 0),
        may_trade: i % 4 != 0,
        trade_locked_until: later(i % 5 == 0),
        joined: i64::from(i) * 50,
        achievement_score: i * 11,
        friends: i % 20,
        guilds: i % 4,
        badges: (1..=i % 4)
            .map(|slot| (slot, format!("BADGE{slot}")))
            .collect(),
    };
    packet::citizen(Some((&them, (i % 10 != 9).then_some(&rank))), NOW)
}

fn room(i: i32) -> (Premises, Bustle) {
    let mut room = sample::room(i + 1);
    room.name = format!("Room é {i}");
    if i % 2 == 0 { "" } else { "Come in" }.clone_into(&mut room.description);
    (room.owner_id, room.owner_name) = (i + 7, format!("user-{}", i + 7));
    room.max_users = 25 + i;
    room.access = of(&DOORS, i);
    room.is_public = i % 5 == 0;
    room.category = i % 6;
    room.trade_mode = i % 3;
    room.tags = of(&TAGS, i).iter().map(|&tag| tag.to_owned()).collect();
    let made = i64::from(i) * 1000;
    let bustle = Bustle {
        people: i * 3,
        is_muted: i % 3 == 0,
    };
    (Premises { room, made }, bustle)
}

fn line(i: i32) -> LogLine {
    LogLine {
        id: i + 1,
        deed: Deed {
            staff: (7, "user-7".to_owned()),
            action: "user.mute".to_owned(),
            target: if i % 2 == 0 { "user" } else { "room" }.to_owned(),
            id: i,
            label: if i % 3 == 0 { "" } else { "Label é" }.to_owned(),
            detail: format!("minutes={i}"),
            at: i64::from(i) * 10,
        },
        is_done: i % 4 != 0,
    }
}

fn sheet(form: i32) -> Result<Packet, WriteError> {
    let rows: [&[&str]; 3] = [&["1", "é"], &["2"], &["3", "b", "too much"]];
    let rows = rows.map(|row| row.iter().map(|&text| text.to_owned()).collect());
    let (about, columns) = (("user.chat", 7), ["time", "message"]);
    match form {
        0 => packet::sheet(about, &columns, &rows),
        1 => packet::sheet(about, &columns, &[]),
        _ => packet::no_sheet(("user.chat", 0), "housekeeping.error.invalid_input"),
    }
}

/// A hotel that opens at this time of the day.
fn closed_until(hour: i32, minute: i32) -> Maintenance {
    Maintenance {
        is_on: true,
        since: i64::from(24 * 3600 + hour * 3600 + minute * 60),
        expected_minutes: 0,
        ..Maintenance::default()
    }
}

fn ours(what: &str) -> Result<Packet, WriteError> {
    let mut parts = what.split('/');
    let name = parts.next().unwrap();
    let numbers: Vec<i32> = parts.map(|part| part.parse().unwrap()).collect();
    match (name, &numbers[..]) {
        ("nobody", _) => packet::citizen(None, NOW),
        ("noroom", _) => packet::room(None),
        ("user", &[i]) => user(i),
        ("room", &[i]) => {
            let (premises, bustle) = room(i);
            packet::room(Some((&premises, bustle)))
        }
        ("rooms", &[count]) => packet::rooms(&(0..count).map(room).collect::<Vec<_>>()),
        ("log", &[count]) => packet::log(&(0..count).map(line).collect::<Vec<_>>()),
        ("done", &[0]) => packet::result("user.mute", Ok(7), ""),
        ("done", &[1]) => packet::result("user.reset_password", Ok(7), "secret"),
        ("done", _) => {
            let why = "housekeeping.error.user_offline";
            packet::result("user.mute", Err(why), "")
        }
        ("overview", _) => {
            // What the emulator says it is. The hotel has a name of its own.
            let tallies = Tallies {
                users: 40,
                rooms: 30,
                tickets: 5,
                bans: 6,
            };
            packet::overview((3, 2), &tallies, 700, "Polaris")
        }
        ("sheet", &[form]) => sheet(form),
        ("maintenance", &[is_on]) => {
            let maintenance = Maintenance {
                is_on: is_on == 1,
                lowest_rank: if is_on == 1 { 7 } else { 5 },
                message: "Closed é".to_owned(),
                ..Maintenance::default()
            };
            packet::maintenance(&maintenance, if is_on == 1 { NOW } else { 0 })
        }
        ("closed", &[hour, minute, home]) => closed_until(hour, minute).closed(home == 1, 0, "UTC"),
        ("refused", &[hour, minute]) => closed_until(hour, minute).refused(0, "UTC"),
        _ => packet::result(what, Err("nobody knows it"), ""),
    }
}

#[test]
fn the_window_is_told_what_the_emulator_tells_it() {
    let path = std::env::var("OCTANE_HOUSE_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/house.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut compared = 0;
    let mut wrong = Vec::new();
    for line in golden.lines().filter(|line| !line.starts_with('#')) {
        let (what, theirs) = line.split_once('\t').unwrap();
        let ours = ours(what).unwrap();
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
    assert!(compared > 170, "only {compared}");
}
