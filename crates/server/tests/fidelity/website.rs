//! Who is believed to be the hotel's website, and what it may ask, held to the emulator's own classes.

use std::collections::HashMap;
use std::fs;

use polaris_server::Settings;
use polaris_server::website::WebsiteCare;
use polaris_server::website::notary::{Doubt, Notary, Signed, keys};
use polaris_server::website::scope::may_ask;
use serde_json::Value;

fn text<'a>(line: &'a Value, name: &str) -> &'a str {
    line.get(name).and_then(Value::as_str).unwrap()
}

fn texts(line: &Value, name: &str) -> Option<Vec<String>> {
    serde_json::from_value(line.get(name)?.clone()).unwrap()
}

/// What the emulator calls it.
const fn name_of(doubt: Doubt) -> &'static str {
    match doubt {
        Doubt::Missing => "MISSING_HEADERS",
        Doubt::Unknown => "UNKNOWN_KEY",
        Doubt::Time => "BAD_TIMESTAMP",
        Doubt::Again => "REPLAY",
        Doubt::Signature => "BAD_SIGNATURE",
    }
}

fn check_signature(line: &Value) {
    let keys = keys(text(line, "keys"));
    let count = line.get("count").and_then(Value::as_u64);
    assert_eq!(u64::try_from(keys.len()).ok(), count, "{line}");
    let known = keys.get(text(line, "id")).map(|key| key.scopes.clone());
    assert_eq!(known, texts(line, "scopes"), "{line}");
    let notary = Notary::default();
    let signed = Signed {
        key: text(line, "id"),
        at: text(line, "ts"),
        nonce: text(line, "nonce"),
        signature: text(line, "signature"),
    };
    let off = line.get("skew").and_then(Value::as_i64).unwrap();
    for turn in ["one", "two"] {
        let body = text(line, "body");
        let checked = notary.check(&keys, signed, body, 1_800_000_000, (off, 600));
        let outcome = checked.map_or_else(name_of, |_| "OK");
        assert_eq!(outcome, text(line, turn), "{turn}: {line}");
    }
}

#[test]
#[ignore = "website.txt is made, and is still to be put into tests/golden by hand"]
fn a_website_is_believed_and_let_as_by_the_emulator() {
    let path = std::env::var("POLARIS_WEBSITE_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/website.txt").to_owned()
    });
    let mut seen = 0;
    for line in fs::read_to_string(path).unwrap().lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        let may = line.get("may").and_then(Value::as_bool);
        match text(&line, "what") {
            "scope" => {
                let scopes = texts(&line, "scopes").unwrap();
                let may_ask = may_ask(&scopes, text(&line, "key"));
                assert_eq!(Some(may_ask), may, "{line}");
            }
            "address" => {
                let name = "cms.api.allowed".to_owned();
                let allowed = HashMap::from([(name, text(&line, "allowed").to_owned())]);
                let care = WebsiteCare::new(&Settings::new(allowed));
                let address = text(&line, "address").parse().unwrap();
                assert_eq!(Some(care.lets_in(address)), may, "{line}");
            }
            _ => check_signature(&line),
        }
        seen += 1;
    }
    assert!(seen > 2_500, "{seen}");
}
