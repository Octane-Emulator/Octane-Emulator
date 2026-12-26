//! How what is typed is read, and what is told of it.

use polaris_server::command::{Closing, Typed, describe, mute_seconds, packet};

use crate::{Fields, lines_of};

const GOLDEN: &str = include_str!("../golden/commands.txt");

fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    lines_of(GOLDEN, kind)
}

#[test]
fn a_line_is_taken_apart_the_same() {
    for mut line in lines("typed") {
        let typed = line.unescaped();
        let is_command = line.text() == "yes";
        let ours = Typed::read(&typed).filter(|ours| ours.word().eq_ignore_ascii_case("probe"));
        assert_eq!(ours.is_some(), is_command, "{typed:?}");
        let Some(ours) = ours else { continue };
        assert_eq!(ours.word(), line.unescaped(), "{typed:?}");
        for index in 0..ours.arguments() {
            let theirs = line.unescaped();
            assert_eq!(ours.argument(index), Some(theirs.as_str()), "{typed:?}");
        }
        assert!(line.is_over(), "{typed:?}");
    }
}

#[test]
fn times_are_read_the_same() {
    for mut line in lines("mute") {
        let typed = line.text();
        let ours = mute_seconds(Some(typed.as_str()).filter(|typed| *typed != "-"));
        let theirs: i32 = line.read();
        assert_eq!(ours.unwrap_or(-1), theirs, "{typed}");
    }
    for mut line in lines("closing") {
        let typed = line.unescaped();
        let ours = Closing::read(&Typed::read(&format!(":stop {typed}")).unwrap());
        let (asks_for, minutes, reason) = (line.text(), line.read(), line.text());
        let theirs = match asks_for.as_str() {
            "NOW" | "SCHEDULE" => Closing::In {
                minutes,
                reason: Some(reason).filter(|reason| reason != "-"),
            },
            "CANCEL" => Closing::Cancel,
            "USAGE" => Closing::Unclear,
            other => panic!("no such thing: {other}"),
        };
        assert_eq!(ours, theirs, "{typed}");
    }
}

#[test]
fn a_command_is_described_the_same() {
    for mut line in lines("entry") {
        let (word, description, help) = (line.unescaped(), line.unescaped(), line.unescaped());
        assert_eq!(describe(&word, &description, &help), line.unescaped());
    }
}

#[test]
fn what_is_told_to_many_is_told_the_same() {
    for mut line in lines("alert") {
        let ours = packet::alert(&line.unescaped()).unwrap();
        line.compare("alert", &ours);
    }
    for mut line in lines("room_alert") {
        let ours = packet::room_alert(&line.unescaped()).unwrap();
        line.compare("room alert", &ours);
    }
    for mut line in lines("note") {
        let ours = packet::note(&line.unescaped()).unwrap();
        line.compare("note", &ours);
    }
    for mut line in lines("hotel_alert") {
        let ours = packet::hotel_alert(&line.unescaped(), &line.text()).unwrap();
        line.compare("hotel alert", &ours);
    }
    for mut line in lines("staff_chat") {
        let words = line.unescaped();
        let (id, name, figure) = (line.read(), line.text(), line.text());
        let ours = packet::staff_chat(&words, id, &name, &figure).unwrap();
        line.compare("staff chat", &ours);
    }
}

#[test]
fn where_to_go_is_told_the_same() {
    for mut line in lines("minutes") {
        let ours = packet::closing(line.read()).unwrap();
        line.compare("minutes", &ours);
    }
    for mut line in lines("forward") {
        let ours = packet::forward(line.read()).unwrap();
        line.compare("forward", &ours);
    }
    for mut line in lines("kicked") {
        line.compare("kicked", &packet::kicked().unwrap());
    }
}
