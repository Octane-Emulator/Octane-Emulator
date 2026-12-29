//! Badges that people draw, and who has the most of them, held to the emulator's own classes.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::sync::Arc;

use polaris_server::emblem::page::picture;
use polaris_server::emblem::{description, drawing, is_drawn, name};
use polaris_server::standing::records::{Collector, Worthy};
use polaris_server::standing::{Person, Standing, board, offset, page, rarity};
use serde_json::{Value, json};

fn text<'a>(line: &'a Value, name: &str) -> &'a str {
    line.get(name).and_then(Value::as_str).unwrap()
}

fn number(line: &Value, name: &str) -> i32 {
    let number = line.get(name).and_then(Value::as_i64).unwrap();
    number.try_into().unwrap()
}

fn bytes(written: &str) -> Vec<u8> {
    let (pairs, _) = written.as_bytes().as_chunks::<2>();
    let byte = |pair: &[u8; 2]| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap();
    pairs.iter().map(byte).collect()
}

/// A picture as it can be seen once it is a GIF.
fn seen(gif: &[u8]) -> String {
    let picture = polaris_photo::Picture::read(gif, |_, _| true).unwrap();
    let mut all = String::new();
    for [red, green, blue, opacity] in picture.points {
        if opacity == 0 {
            all.push_str("- ");
        } else {
            write!(all, "{red:02x}{green:02x}{blue:02x} ").unwrap();
        }
    }
    all.trim_end().to_owned()
}

/// What comes of a picture, and what came of it in the emulator.
fn drawn(line: &Value) -> (String, String) {
    let ours = match drawing::read(&bytes(text(line, "file"))) {
        Ok(picture) => seen(&drawing::gif(&picture).unwrap()),
        Err(fault) => format!("{:?}", fault.words()),
    };
    let theirs = match line.get("points") {
        Some(points) => points.as_str().unwrap().to_owned(),
        None => format!("{:?}", (text(line, "code"), text(line, "error"))),
    };
    (ours, theirs)
}

fn check_boards(line: &Value) {
    let (mut collectors, mut worthy) = (Vec::new(), Vec::new());
    let mut people = BTreeMap::new();
    for one in line.get("people").and_then(Value::as_array).unwrap() {
        let person = Arc::new(Person {
            user: number(one, "id"),
            name: text(one, "name").to_owned(),
            look: text(one, "look").to_owned(),
        });
        people.insert(person.user, Arc::clone(&person));
        collectors.push(Collector {
            person: Arc::clone(&person),
            badges: number(one, "badges"),
            by_rarity: serde_json::from_value(one.get("counts").unwrap().clone()).unwrap(),
        });
        worthy.push(Worthy {
            person,
            score: number(one, "score"),
        });
    }
    let standing = Standing::new(Vec::new(), &collectors, worthy);
    let viewer = number(line, "viewer");
    let viewer = (viewer > 0).then(|| Person {
        user: viewer,
        name: format!("u{viewer}"),
        look: "l".to_owned(),
    });
    for (name, theirs) in line.get("boards").and_then(Value::as_object).unwrap() {
        let ours = board(standing.board(name).unwrap(), viewer.as_ref());
        assert_eq!(json!(ours), *theirs, "{name}");
    }
    let from = usize::try_from(number(line, "from")).unwrap();
    let ours = page(standing.board("totalBadges").unwrap(), from);
    assert_eq!(Some(&json!(ours)), line.get("page"));
}

#[test]
#[ignore = "emblems.txt is made, and is still to be put into tests/golden by hand"]
fn badges_are_drawn_and_counted_as_in_the_emulator() {
    let path = std::env::var("POLARIS_EMBLEMS_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/emblems.txt").to_owned()
    });
    let mut seen = 0;
    let mut wrong = Vec::new();
    for (at, line) in fs::read_to_string(path).unwrap().lines().enumerate() {
        let line: Value = serde_json::from_str(line).unwrap();
        let what = text(&line, "what");
        match what {
            "text" => {
                let sent = text(&line, "sent");
                assert_eq!(name(sent), text(&line, "64"), "{line}");
                assert_eq!(description(sent), text(&line, "255"), "{line}");
            }
            "id" => {
                let is = line.get("is").and_then(Value::as_bool);
                assert_eq!(Some(is_drawn(text(&line, "id"))), is, "{line}");
            }
            "image" => {
                let theirs = line.get("bytes").map(|_| bytes(text(&line, "bytes")));
                assert_eq!(picture(text(&line, "sent")), theirs, "{line}");
            }
            "offset" => assert_eq!(offset(text(&line, "sent")), number(&line, "is"), "{line}"),
            "rarity" => assert_eq!(rarity(number(&line, "owners")), text(&line, "is"), "{line}"),
            "boards" => check_boards(&line),
            _ => {
                let (ours, theirs) = drawn(&line);
                // The emulator does not look at what a file says that its own checksum is.
                let is_damaged = matches!(what, "header" | "cut" | "flipped")
                    && ours.contains("could not be decoded");
                if ours != theirs && !is_damaged {
                    let short = |text: &str| text.chars().take(90).collect::<String>();
                    wrong.push(format!(
                        "{}: {what}\n  {}\n  {}",
                        at + 1,
                        short(&ours),
                        short(&theirs)
                    ));
                }
            }
        }
        seen += 1;
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(seen > 700, "{seen}");
}
