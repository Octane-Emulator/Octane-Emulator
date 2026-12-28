//! What clients are told of events in rooms, held to what the emulator's own classes write.

use std::fmt::Write as _;

use polaris_server::event::packet::{self, Hitch, Part};
use polaris_server::event::{LONGEST_TEXT, LONGEST_TITLE, RoomEvent, changed, renamed};
use polaris_server::sample;

const NOW: i64 = 1_700_000_000;

fn golden() -> String {
    let path = std::env::var("POLARIS_EVENTS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/events.txt").into());
    std::fs::read_to_string(path).unwrap()
}

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

fn dotted(text: &str) -> String {
    let mut all = ".".to_owned();
    for byte in text.bytes() {
        write!(all, "{byte:02x}").unwrap();
    }
    all
}

fn number<T: std::str::FromStr>(written: &str) -> T {
    written.parse().unwrap_or_else(|_| panic!("{written}"))
}

/// What the hotel makes of a line, and what the emulator did.
fn both(line: &[&str]) -> (String, String) {
    let packet = match line {
        ["none", _] => packet::none(),
        ["over", _] => packet::over(),
        ["maynot", why, _] => packet::may_not(if *why == "1" {
            Hitch::NotInARoom
        } else {
            Hitch::NotTheirs
        }),
        [
            "on",
            id,
            owner,
            name,
            title,
            said,
            since,
            until,
            category,
            _,
        ] => {
            let mut room = sample::room(number(id));
            (room.owner_id, room.owner_name) = (number(owner), text(name));
            let event = RoomEvent {
                title: text(title),
                text: text(said),
                since: number(since),
                until: number(until),
                category: number(category),
            };
            packet::on(&room, &event, NOW)
        }
        ["worded", part, said, _] => {
            let part = if *part == "0" {
                Part::Title
            } else {
                Part::Text
            };
            packet::worded(part, &text(said))
        }
        ["friend", friend, title, _] => {
            polaris_server::friend::packet::hosts(number(friend), &text(title))
        }
        ["places", rooms, _] => {
            let rooms = rooms.split(',').filter_map(|room| room.split_once(':'));
            let rooms: Vec<_> = rooms.map(|(id, name)| (number(id), text(name))).collect();
            packet::places(&rooms)
        }
        // Nothing is the same as what was there before when that was this.
        ["sent", sent, title, said] => {
            let kept = |most| dotted(&changed(&text(sent), "\u{1}", most));
            let ours = format!("{} {}", kept(LONGEST_TITLE), kept(LONGEST_TEXT));
            return (ours, format!("{title} {said}"));
        }
        ["kept", sent, was, title, said, blank] => {
            let words = changed(&text(sent), &text(was), LONGEST_TEXT);
            let ours = format!(
                "{} {}",
                dotted(&renamed(&text(sent), &text(was))),
                dotted(&words)
            );
            let title = if *blank == "true" { was } else { title };
            return (ours, format!("{title} {said}"));
        }
        _ => panic!("{line:?}"),
    };
    let theirs = (*line.last().unwrap()).to_owned();
    (super::hex(&packet.unwrap()), theirs)
}

#[test]
#[ignore = "waits for the emulator's answers in golden/events.txt, which its owner uploads"]
fn events_are_told_of_as_in_the_emulator() {
    let mut compared = 0;
    for (at, whole) in golden().lines().enumerate() {
        if whole.starts_with('#') {
            continue;
        }
        let line: Vec<&str> = whole.split('\t').collect();
        let (ours, theirs) = both(&line);
        assert_eq!(ours, theirs, "line {}: {whole}", at + 1);
        compared += 1;
    }
    assert!(compared > 1000, "{compared}");
}
