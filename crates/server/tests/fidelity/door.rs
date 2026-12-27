//! Who waits for a place in a full room, and what is said at its door, held to the emulator's own lines.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use polaris_server::command::packet::forward;
use polaris_server::room::line::{Aim, Hall, Lines};
use polaris_server::room::packet;

use super::hex;

/// The answers, which only somebody who works on the hotel can put beside the others.
fn golden() -> String {
    let path = std::env::var("POLARIS_DOOR_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/door.txt").into());
    std::fs::read_to_string(path).unwrap()
}

/// The hotel as far as lines go.
struct Day {
    lines: Lines,
    here: BTreeSet<i32>,
    told: Vec<String>,
}

impl Day {
    fn new() -> Self {
        Self {
            lines: Lines::new(Duration::from_secs(30)),
            here: (1..=7).collect(),
            told: Vec::new(),
        }
    }

    fn tell(&mut self, user: i32, packet: &polaris_protocol::Packet) {
        self.told.push(format!("{user}:{}", hex(packet)));
    }

    fn tell_line(&mut self, room: i32) {
        let here = self.here.clone();
        let is_in_club = |user| here.contains(&user).then_some(user % 3 == 0);
        for at in self.lines.positions(room, is_in_club) {
            self.tell(at.user, &packet::in_line(room, at).unwrap());
        }
    }

    /// What comes of something that happens.
    fn run(&mut self, what: &str, numbers: &[i32], now: Instant) -> String {
        match (what, numbers) {
            ("full", &[room, user, crowd, max_users]) => {
                let hall = Hall {
                    room,
                    crowd,
                    max_users,
                };
                let has_to_wait = !self.lines.has_place(hall, user, now);
                if has_to_wait {
                    self.lines.join(room, user, Aim::Visit);
                    self.tell_line(room);
                    self.tell(user, &polaris_game::room::packet::hotel_view().unwrap());
                }
                has_to_wait.to_string()
            }
            ("turn", &[room, crowd, max_users]) => {
                let hall = Hall {
                    room,
                    crowd,
                    max_users,
                };
                let here = self.here.clone();
                if let Ok(next) = self.lines.next(hall, now, |user| here.contains(&user)) {
                    if let Some((user, aim)) = next {
                        if aim == Aim::Watch {
                            self.tell(user, &packet::no_longer_watches(room).unwrap());
                        }
                        self.tell(user, &forward(room).unwrap());
                    }
                    self.tell_line(room);
                }
                String::new()
            }
            ("switch", &[room, user, aim]) => {
                let is_in_line = self.lines.switch(room, user, Aim::from_wire(aim).unwrap());
                if is_in_line {
                    self.tell_line(room);
                }
                is_in_line.to_string()
            }
            ("leave", &[room, user]) => {
                let was_in_line = self.lines.leave(room, user);
                if was_in_line {
                    self.tell_line(room);
                }
                was_in_line.to_string()
            }
            ("all", &[user, entered]) => {
                let changed = self.lines.leave_all(user, entered);
                for &room in &changed {
                    self.tell_line(room);
                }
                let changed: Vec<String> = changed.iter().map(i32::to_string).collect();
                changed.join(" ")
            }
            ("late", &[room, user]) => {
                let before = now.checked_sub(Duration::from_secs(10)).unwrap();
                self.lines.hold(room, user, before);
                String::new()
            }
            ("out", &[user]) => {
                self.lines.leave_all(user, 0);
                self.here.remove(&user);
                String::new()
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
#[ignore = "tests/golden/door.txt is still to be put there"]
fn people_wait_in_line_as_they_do_there() {
    let now = Instant::now() + Duration::from_secs(60);
    let mut day = Day::new();
    let mut seen = 0;
    for (number, line) in golden().lines().enumerate() {
        if line.starts_with('#') || line.starts_with("packet") {
            continue;
        }
        if line == "day" {
            day = Day::new();
            continue;
        }
        let (what, came) = line.split_once("\t|\t").unwrap();
        let (became, told) = came.split_once('\t').unwrap();
        let mut words = what.split('\t');
        let what = words.next().unwrap();
        let numbers: Vec<i32> = words.map(|word| word.parse().unwrap()).collect();
        assert_eq!(day.run(what, &numbers, now), became, "{number}: {line}");
        assert_eq!(
            std::mem::take(&mut day.told).join(","),
            told,
            "{number}: {line}"
        );
        seen += 1;
    }
    assert!(seen > 2_000, "{seen}");
}

#[test]
#[ignore = "tests/golden/door.txt is still to be put there"]
fn the_bell_sounds_the_same() {
    let golden = golden();
    let mut seen = 0;
    for line in golden.lines().filter(|line| line.starts_with("packet")) {
        let [_, what, frame] = line.split('\t').collect::<Vec<_>>()[..] else {
            panic!("{line}");
        };
        let packet = match what {
            "rings" => packet::rings("Ada"),
            "waits" => packet::rings(""),
            "done" => packet::doorbell_done(77, "Ada"),
            "open" => packet::doorbell_done(77, ""),
            "denied" => packet::nobody_answered(77),
            other => panic!("{other}"),
        };
        assert_eq!(hex(&packet.unwrap()), frame, "{what}");
        seen += 1;
    }
    assert_eq!(seen, 5);
}
