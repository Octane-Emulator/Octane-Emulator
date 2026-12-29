//! How the hotel is doing, as the client reads it, held to the emulator's own classes.

use std::fs;
use std::time::Duration;

use polaris_server::gauges::page::shown;
use polaris_server::gauges::report::{
    Check, Condition, Dashboard, Health, Lapse, Memory, Player, RoomRow,
};
use polaris_server::gauges::{Present, Waits};
use serde_json::{Value, json};

fn part<'a>(line: &'a Value, name: &str) -> &'a Value {
    line.get(name).unwrap()
}

fn list<'a>(line: &'a Value, name: &str) -> &'a [Value] {
    part(line, name).as_array().unwrap()
}

fn text(line: &Value, name: &str) -> String {
    part(line, name).as_str().unwrap().to_owned()
}

fn number(line: &Value, name: &str) -> i32 {
    i32::try_from(part(line, name).as_i64().unwrap()).unwrap()
}

fn yes(line: &Value, name: &str) -> bool {
    part(line, name).as_bool().unwrap()
}

fn component(name: &str) -> &'static str {
    let parts = [
        "runtime",
        "database",
        "tcp",
        "websocket",
        "executor",
        "schedulers",
        "jvm",
    ];
    parts.into_iter().find(|part| *part == name).unwrap()
}

fn check(line: &Value) -> Check {
    Check {
        component: component(&text(line, "component")),
        status: match text(line, "status").as_str() {
            "HEALTHY" => Condition::Healthy,
            "DEGRADED" => Condition::Degraded,
            _ => Condition::Unhealthy,
        },
        critical: yes(line, "critical"),
        detail: text(line, "detail"),
    }
}

fn person(line: &Value) -> Present {
    Present {
        user: number(line, "id"),
        name: text(line, "username"),
        rank: text(line, "rank"),
        room: number(line, "roomId"),
        hides: yes(line, "hides"),
        is_private: yes(line, "private"),
    }
}

/// The same with nothing in it but what everything is called and what sort of thing it is.
fn shape(value: &Value) -> Value {
    match value {
        Value::Object(parts) => parts
            .iter()
            .map(|(name, value)| (name.clone(), shape(value)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        Value::Array(parts) => parts.first().map(shape).into_iter().collect(),
        Value::String(_) => "a text".into(),
        Value::Number(_) => "a number".into(),
        Value::Bool(_) => "yes or no".into(),
        Value::Null => Value::Null,
    }
}

/// One of everything there can be on the page.
fn page() -> Value {
    let mut page = Dashboard {
        memory_history: vec![Memory::default()],
        users: vec![Player::default()],
        rooms: vec![RoomRow::default()],
        ..Dashboard::default()
    };
    page.persistence_operations.recent_failures = vec![Lapse::default()];
    page.health = Health::of(
        1,
        vec![Check {
            status: Condition::Degraded,
            ..Check::default()
        }],
    );
    json!(page)
}

fn wait(line: &Value) {
    let mut waits = Waits::default();
    for nanos in list(line, "waits") {
        waits.note(Duration::from_nanos(nanos.as_u64().unwrap()));
    }
    let said = part(line, "said");
    let real = |name| part(said, name).as_f64().unwrap();
    assert_eq!(
        i64::from(waits.count()),
        part(said, "samples").as_i64().unwrap()
    );
    for (ours, theirs) in [
        (waits.average(), real("averageMs")),
        (waits.most(), real("p95Ms")),
        (waits.longest(), real("maxMs")),
    ] {
        assert!((ours - theirs).abs() < 1e-6, "{ours} for {theirs}: {line}");
    }
}

#[test]
fn the_emulator_tells_the_same_of_how_it_is_doing() {
    let file = std::env::var("POLARIS_GAUGES_GOLDEN").unwrap_or_else(|_| {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/gauges.txt").to_owned()
    });
    let recording = fs::read_to_string(file).unwrap();
    let mut lines = 0;
    for line in recording.lines() {
        let line: Value = serde_json::from_str(line).unwrap();
        lines += 1;
        match text(&line, "kind").as_str() {
            "health" => {
                let checks = list(&line, "checks").iter().map(check).collect();
                let health = Health::of(part(&line, "at").as_i64().unwrap(), checks);
                assert_eq!(&json!(health), part(&line, "said"));
            }
            "waits" => wait(&line),
            "users" => {
                let people: Vec<Present> = list(&line, "people").iter().map(person).collect();
                let shown = shown(&people, yes(&line, "finds"));
                assert_eq!(&json!(shown), part(&line, "said"), "{line}");
            }
            _ => {
                let theirs = part(&line, "said");
                let ours = page();
                assert_eq!(shape(&ours), shape(theirs));
                // What is not counted here says what the emulator says when it has nothing to count.
                for name in ["resilience", "turnstileCircuit", "smtpCircuit"] {
                    assert_eq!(part(&ours, name), part(theirs, name));
                }
                let network = |page| part(part(page, "network"), "packetBackpressure").clone();
                assert_eq!(network(&ours), network(theirs));
            }
        }
    }
    assert!(lines > 100);
}
