//! What becomes of a line on its way to a room, and what a client is told of its own chat.

use std::iter::zip;
use std::time::Instant;

use polaris_game::Rights;
use polaris_server::account::{Account, Grant};
use polaris_server::chat::{
    Bubble, ChatRecord, Editor, Etiquette, FloodRules, OnFlood, Pace, Verdict, Word, packet, plain,
};
use polaris_server::{House, sample};

use crate::{Fields, lines_of};

const GOLDEN: &str = include_str!("../golden/chat.txt");

/// The time it is for the accounts, which matters to their club only.
const NOW: i64 = 1_000;

fn lines(kind: &str) -> impl Iterator<Item = Fields> {
    lines_of(GOLDEN, kind)
}

#[test]
fn every_sign_is_read_as_the_same_letter() {
    let mut read = 0;
    for mut line in lines("letter") {
        let letter = line.text().replace("\\\\", "\\");
        for sign in line.text().split(' ') {
            let code = u32::from_str_radix(sign, 16).unwrap();
            let sign = char::from_u32(code).unwrap();
            let ours = plain(&sign.to_lowercase().to_string());
            assert_eq!(ours, letter, "{sign} {code:x}");
            read += 1;
        }
    }
    assert!(read > 2_000, "{read}");
}

/// Signs that are newer than the Unicode the emulator knows.
const NEWER: [char; 6] = ['₝', '₞', '₟', '꟱', '\u{1dfd3}', '\u{1dfd5}'];

/// The other way round: what they read as nothing, so do we.
#[test]
fn nothing_else_is_read_as_a_letter() {
    let known: std::collections::HashSet<u32> = lines("letter")
        .flat_map(|mut line| {
            line.text();
            let signs = line.text();
            let codes: Vec<u32> = signs
                .split(' ')
                .map(|sign| u32::from_str_radix(sign, 16).unwrap())
                .collect();
            codes
        })
        .collect();
    let more: Vec<char> = ('\u{80}'..'\u{30000}')
        .filter(|sign| !known.contains(&u32::from(*sign)) && !NEWER.contains(sign))
        .filter(|sign| !plain(&sign.to_lowercase().to_string()).is_empty())
        .collect();
    assert!(more.is_empty(), "{more:?}");
}

#[test]
fn a_text_is_read_the_same() {
    for mut line in lines("plain") {
        let text = line.text();
        assert_eq!(plain(&text.to_lowercase()), line.text(), "{text:?}");
    }
}

/// The hotel the lines were said in.
fn editor(sees_through: bool) -> Editor {
    let etiquette = Etiquette {
        filters_rooms: true,
        sees_through,
        ..House::default().chat
    };
    let word = |text: &str, replacement: &str| Word {
        text: text.to_owned(),
        replacement: replacement.to_owned(),
        ..Word::default()
    };
    let words = vec![
        word("com", "bobba"),
        word("idiot", "angel"),
        Word {
            hides: true,
            ..word("secret", "")
        },
        Word {
            is_reported: true,
            ..word("scam", "")
        },
    ];
    let bubble = |number, sold_by| Bubble {
        number,
        permission: String::new(),
        sold_by,
        stirs_furniture: true,
        gives_way: true,
    };
    let bubbles = vec![
        bubble(200, 0),
        bubble(1028, 1),
        bubble(10_000, 1),
        bubble(10_001, 1),
    ];
    Editor::new(&etiquette, words, bubbles)
}

/// The numbers are written `0` and `1` in these lines.
fn is_so(line: &mut Fields) -> bool {
    line.read::<u8>() == 1
}

fn speaker(line: &mut Fields) -> Account {
    let mut account = sample::account(2);
    account.rank.permissions = ["acc_anychatcolor", "acc_ambassador", "acc_chat_no_filter"]
        .into_iter()
        .filter(|_| is_so(line))
        .map(|permission| (permission.to_owned(), Grant::Held))
        .collect();
    account.club.until = if is_so(line) { NOW + 1 } else { NOW };
    account
}

#[test]
fn a_line_is_worded_the_same() {
    for (kind, sees_through) in [("seen", true), ("said", false)] {
        let editor = editor(sees_through);
        for mut line in lines(kind) {
            let account = speaker(&mut line);
            let text = line.text();
            let ours = editor.word(&text, line.read(), &account, NOW);
            assert_eq!(ours.written, line.text(), "{text:?}");
            assert_eq!(ours.text, line.text(), "{text:?}");
            assert_eq!(ours.emotion.number(), line.read::<i32>(), "{text:?}");
            assert_eq!(ours.bubble, line.read::<i32>(), "{text:?}");
            assert_eq!(ours.is_reported.is_some(), is_so(&mut line), "{text:?}");
        }
    }
}

#[test]
fn lines_are_given_out_at_the_same_pace() {
    let rules = FloodRules {
        asks_for_a_pause: false,
        on_flood: OnFlood::Drop,
        counts_with_rights: false,
    };
    for mut line in lines("budget") {
        let (times, theirs) = (line.text(), line.text());
        let mut pace = Pace::default();
        for (time, may_be_said) in zip(times.split(' '), theirs.chars()) {
            let millis = time.parse().unwrap();
            let ours = pace.count(&rules, 0, Rights::None, Instant::now(), millis);
            assert_eq!(ours == Verdict::Said, may_be_said == 'y', "{time}");
        }
    }
}

#[test]
fn a_mute_and_whom_somebody_ignores_are_told_the_same() {
    for mut line in lines("flood") {
        let seconds = line.read();
        line.compare("flood", &packet::silenced(seconds).unwrap());
    }
    for mut line in lines("muted") {
        let seconds = line.read();
        line.compare("muted", &packet::muted(seconds).unwrap());
    }
    for mut line in lines("ignored") {
        let users = line.text();
        let ignored = users
            .split_whitespace()
            .map(|user| user.parse().unwrap())
            .collect();
        let record = ChatRecord {
            ignored,
            ..ChatRecord::default()
        };
        line.compare("ignored", &packet::ignored(&record.ignored).unwrap());
    }
}
