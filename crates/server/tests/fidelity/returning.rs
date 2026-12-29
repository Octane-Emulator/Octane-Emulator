//! People who come back, held to the emulator's own classes.

use std::fs;

use polaris_server::House;
use polaris_server::returning::{Mark, ReturnCare};
use polaris_server::session::packet::logged_in;
use serde_json::Value;

fn text<'a>(line: &'a Value, name: &str) -> &'a str {
    line.get(name).and_then(Value::as_str).unwrap()
}

fn whole(line: &Value, name: &str) -> i32 {
    let value = line.get(name).and_then(Value::as_i64).unwrap();
    value.try_into().unwrap()
}

fn is(line: &Value, name: &str) -> bool {
    line.get(name).and_then(Value::as_bool).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    let written: Vec<String> = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    written.concat()
}

#[test]
fn coming_back_is_judged_as_the_emulator_does() {
    let file = std::env::var("POLARIS_RETURNING_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/returning.txt").to_owned()
    });
    let mut lines = 0;
    for line in fs::read_to_string(file).unwrap().lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        let mark = |line: &Value| Mark::of(text(line, "token")).map(|mark| hex(&mark.0));
        match text(&line, "kind") {
            "greeting" => {
                assert_eq!(mark(&line).unwrap(), text(&line, "mark"));
                let room = whole(&line, "room");
                // Nobody is told of a room who does not go on in it, which the emulator leaves to whoever asks.
                if is(&line, "goes_on") || room <= 0 {
                    let goes_on_in = is(&line, "goes_on").then_some(room);
                    let token = text(&line, "token");
                    let token = if is(&line, "has_token") { token } else { "" };
                    let packet = logged_in(goes_on_in, token).unwrap();
                    let said = text(&line, "said");
                    assert_eq!(said, hex(packet.frame()), "{line}");
                }
            }
            "token" => assert_eq!(
                mark(&line).as_deref(),
                line.get("mark").and_then(Value::as_str),
                "{line}"
            ),
            "ticket" => {
                let care = ReturnCare {
                    waits_for: whole(&line, "waits_for"),
                    ..House::default().returning
                };
                assert_eq!(care.ticket_lasts(), whole(&line, "lasts"));
            }
            other => panic!("{other}"),
        }
        lines += 1;
    }
    assert!(lines > 0);
}
