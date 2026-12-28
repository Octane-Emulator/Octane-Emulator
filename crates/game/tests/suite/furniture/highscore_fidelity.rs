//! Boards for the best scores, held to what the emulator's own classes made of marks at random.
//!
//! `tests/golden/highscores.txt` has these lines for each board:
//!
//! - `>`: its name, where the hotel is, what time it is, its state or `-` for none, which is `0`, and which copy of how many it is or `-`;
//! - `mark`: the users of a team, their score, whether they have won, and when that was;
//! - `< kept`: which of the marks are left once it has been looked through;
//! - `< shown`: its state as clients are sent it;
//! - `< best`: the best score of a user;
//! - `raise`: the users wired gives points to, how many and when, and `< marks`: all marks after that.

use std::collections::BTreeMap;
use std::sync::Arc;

use jiff::tz::TimeZone;
use polaris_game::furniture::highscore::{HighScores, Mark, Marks, Sort};
use polaris_game::furniture::{Limited, packet};

use super::details_fidelity::{hex, item};

const GOLDEN: &str = include_str!("../../golden/highscores.txt");

/// Those that anybody knows by name.
const PEOPLE: [&str; 7] = ["anna", "Bob", "zeno", "èva", "😀x", "～y", "bob"];

/// What comes before the state in the packet it is looked for in: its length, its number and that of the board.
const BEFORE: usize = 22;

fn users(text: &str) -> Vec<i32> {
    let users = text.split(',').filter(|user| !user.is_empty());
    users.map(|user| user.parse().unwrap()).collect()
}

fn mark(text: &str) -> Mark {
    let words: Vec<&str> = text.split(' ').collect();
    let [team, score, has_won, at] = *words else {
        panic!("no mark: {text}");
    };
    Mark {
        users: users(team),
        score: score.parse().unwrap(),
        has_won: has_won == "1",
        at: at.parse().unwrap(),
    }
}

fn written(mark: &Mark) -> String {
    let users: Vec<String> = mark.users.iter().map(ToString::to_string).collect();
    let has_won = u8::from(mark.has_won);
    format!("{} {} {has_won} {}", users.join(","), mark.score, mark.at)
}

#[test]
fn boards_show_and_forget_what_the_emulator_has_them() {
    let names: BTreeMap<i32, Arc<str>> = (1..).zip(PEOPLE.map(Into::into)).collect();
    let boards: Vec<&str> = GOLDEN.split("\n> ").skip(1).collect();
    for text in &boards {
        let mut lines = text.lines();
        let head: Vec<&str> = lines.next().unwrap().split(' ').collect();
        let [name, zone, now, state, copy] = *head else {
            panic!("no board: {head:?}");
        };
        let zone = TimeZone::get(zone).unwrap();
        let now: i64 = now.parse().unwrap();
        let all = text.lines().filter_map(|line| line.strip_prefix("mark "));
        let all: Vec<Mark> = all.map(mark).collect();
        let marks = Marks {
            all: all.clone(),
            names: names.clone(),
        };
        let mut board = HighScores::new(Sort::named(name), marks);
        board.draw(now, &zone);
        for line in lines.filter(|line| !line.starts_with("mark ")) {
            let words: Vec<&str> = line.split(' ').collect();
            match *words {
                ["<", "kept", ref which @ ..] => {
                    let which = which.iter().map(|place| place.parse::<usize>().unwrap());
                    let kept: Vec<Mark> = which.map(|place| all[place].clone()).collect();
                    assert_eq!(board.marks(), kept, "{name} at {now}");
                }
                ["<", "shown", shown] => {
                    let mut piece = item("wf_highscore", false, "0").item;
                    piece.state = if state == "-" { "0" } else { state }.to_owned();
                    piece.limited = copy.split_once('/').map(|(number, of)| Limited {
                        number: number.parse().unwrap(),
                        of: of.parse().unwrap(),
                    });
                    piece.scores = Some(Arc::new(board.clone()));
                    let sent = hex(&packet::item_data(&piece).unwrap());
                    assert_eq!(&sent[BEFORE - 2..], shown, "{name} at {now}");
                }
                ["<", "best", user, best] => {
                    let user = user.parse().unwrap();
                    assert_eq!(board.best_of(user).to_string(), best, "{name}: {user}");
                }
                ["raise", team, points, at] => {
                    let (points, at) = (points.parse().unwrap(), at.parse().unwrap());
                    board.raise(users(team), points, at);
                }
                ["<", "marks", ..] => {
                    let ours: Vec<String> = board.marks().iter().map(written).collect();
                    let theirs: Vec<&str> = line.split(" | ").skip(1).collect();
                    assert_eq!(ours, theirs, "{name} at {now}");
                }
                _ => panic!("what is this: {line}"),
            }
        }
    }
    assert!(boards.len() > 100, "only {} boards", boards.len());
}
