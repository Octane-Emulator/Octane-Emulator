//! What the monitor of a room makes of what comes up, held to the emulator.
//!
//! `tests/golden/wired_monitor.txt` was written by the class of the emulator that keeps it and by the composers that send it. The
//! fields of a line have tabs in between, and a backslash goes before what is no letter. The second is the time, in thousandths
//! of a second since 1970, but for these:
//!
//! - `rules`: a new monitor. How long a window is, how much work there is time for and how much may wait, how long a stack may
//!   take on the whole and at most, how many hundredths of the work are a lot and for how many windows, for how many windows
//!   stacks have to take too long, how many hundredths of what waits are a lot, and for how long wired is stopped;
//! - `done`: something does not wait any longer;
//! - `clear`: what has come up is forgotten.
//!
//! The others are:
//!
//! - `work`: so much is to be done, and whether there is time for it;
//! - `wait`: something is to wait, and whether it may;
//! - `ran`: a stack has taken so long;
//! - `note`: something has come up, by its name;
//! - `stop`: wired is stopped;
//! - `log`: a box writes something down, so grave;
//! - `5101`, `15`, `1891` and `918`: what is sent of it then, byte by byte. The third has the counts and limits that go in it
//!   first, and the last the page, its size, how grave and where from, and what there is to be in it. If it is more than 160
//!   bytes, it is only how many there are and a sum of them (FNV-1a).
//!
//! All that is about something ends with its name, its number and why.
//!
//! In the emulator nothing more is done in a window once there was too little time for something. Here there is for whatever
//! still fits, so nothing more was asked for in such a window when this was recorded.

use jiff::tz::TimeZone;
use polaris_game::{About, LogLevel, LogQuery, Monitor, MonitorRules, Trouble};
use polaris_protocol::{Packet, WriteError};

const GOLDEN: &str = include_str!("../../golden/wired_monitor.txt");

/// A field with its signs put back.
fn plain(field: &str) -> String {
    let mut plain = String::new();
    let mut letters = field.chars();
    while let Some(letter) = letters.next() {
        plain.push(match (letter, letter == '\\') {
            (_, true) => match letters.next() {
                Some('t') => '\t',
                Some('n') => '\n',
                other => other.expect("something after a backslash"),
            },
            (letter, false) => letter,
        });
    }
    plain
}

fn number<T: TryFrom<i64>>(field: &str) -> T {
    let number: i64 = field.parse().expect("a number");
    T::try_from(number).ok().expect("a number that fits")
}

/// A rule, which is nothing if it is below that.
fn rule(field: &str) -> u32 {
    number::<i64>(field).max(0).try_into().expect("a rule")
}

/// A packet as it is written down, which is a sum of it if that is what there is to compare it with.
fn sent(packet: Result<Packet, WriteError>, expected: &str) -> String {
    use std::fmt::Write;
    let packet = packet.expect("a packet");
    let frame = packet.frame();
    if expected.starts_with('#') {
        let sum = frame.iter().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
            (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
        });
        return format!("#{}:{sum:016x}", frame.len());
    }
    frame.iter().fold(String::new(), |mut hex, byte| {
        write!(hex, "{byte:02x}").expect("writing to a string");
        hex
    })
}

/// What a line is about, and why.
fn about(fields: &[String]) -> (String, About) {
    let [.., name, item, why] = fields else {
        panic!("no line about anything: {fields:?}");
    };
    (why.clone(), About::new(name, number(item)))
}

fn trouble(name: &str) -> Trouble {
    let mut all = Trouble::ALL.into_iter();
    all.find(|trouble| trouble.name() == name).expect(name)
}

/// Does what a line says, or gives back what is sent and what was.
fn play(monitor: &mut Monitor, line: &[String]) -> Option<(String, String)> {
    let is = |field: &str| field == "1";
    match line[0].as_str() {
        "rules" => {
            let [
                window,
                work,
                waiting,
                average,
                peak,
                busy,
                busy_windows,
                slow_windows,
                waits,
                stops,
            ] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10].map(|index: usize| rule(&line[index]));
            *monitor = Monitor::new(MonitorRules {
                window,
                work,
                waiting,
                average,
                peak,
                slow_windows,
                busy_percent: busy,
                busy_windows,
                waiting_percent: waits,
                stops_for: stops,
                ..MonitorRules::default()
            });
            return None;
        }
        "done" => {
            monitor.end_wait();
            return None;
        }
        "clear" => {
            monitor.clear();
            return None;
        }
        _ => {}
    }

    let now = number(&line[1]);
    match line[0].as_str() {
        "work" => {
            let admitted = monitor.admits(rule(&line[2]), now, || about(line));
            assert_eq!(admitted, is(&line[3]), "{line:?}");
        }
        "wait" => assert_eq!(monitor.admits_wait(now, || about(line)), is(&line[2])),
        "ran" => monitor.has_run(number(&line[2]), now, || about(line)),
        "note" => {
            let (why, about) = about(line);
            monitor.come_to(now);
            monitor.report(trouble(&line[2]), now, &why, about);
        }
        "stop" => {
            monitor.stop(now, &line[3], About::named(&line[2]));
            assert!(monitor.is_stopped(now));
        }
        "log" => {
            let (text, about) = about(line);
            let level = LogLevel::of(number(&line[2])).expect("a level");
            monitor.come_to(now);
            monitor.write(level, now, &text, about);
        }
        packet => {
            monitor.come_to(now);
            let packet = match packet {
                "5101" => monitor.everything(now),
                "15" => monitor.troubles(now),
                "1891" => {
                    let counts: Vec<usize> = line[2].split(' ').map(number).collect();
                    let pairs: Vec<_> = counts.chunks(2).map(|pair| (pair[0], pair[1])).collect();
                    monitor.stats(pairs.try_into().expect("five of them"))
                }
                "918" => {
                    let query = LogQuery {
                        page: number(&line[2]),
                        size: number(&line[3]),
                        level: number(&line[4]),
                        source: number(&line[5]),
                        text: line[6].clone(),
                    };
                    let rome = TimeZone::get("Europe/Rome").expect("a place");
                    monitor.page(&query, &rome)
                }
                other => panic!("no such line: {other}"),
            };
            let expected = line.last().expect("what was sent").clone();
            return Some((sent(packet, &expected), expected));
        }
    }
    None
}

#[test]
fn it_makes_the_same_of_everything_that_comes_up() {
    let mut monitor = Monitor::default();
    let mut compared = 0;
    let recorded = std::env::var("POLARIS_WIRED_MONITOR");
    let recorded = recorded.map(|path| std::fs::read_to_string(path).expect("a recording"));
    let golden = recorded.unwrap_or_else(|_| GOLDEN.to_owned());
    for (index, line) in golden.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let fields: Vec<String> = line.split('\t').map(plain).collect();
        if let Some((sent, expected)) = play(&mut monitor, &fields) {
            assert_eq!(sent, expected, "line {}: {line}", index + 1);
            compared += 1;
        }
    }
    assert!(compared > 100);
}
