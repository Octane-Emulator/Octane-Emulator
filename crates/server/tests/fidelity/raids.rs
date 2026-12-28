//! Keeping raids out of rooms, held to what the emulator's own manager does.

use std::collections::BTreeSet;

use polaris_game::room::packet::hotel_view;
use polaris_server::command::packet::kicked;
use polaris_server::raid::{
    Fate, Guard, Look, RaidCare, Saved, Upshot, Visitor, Watch, Wish, packet,
};
use polaris_server::room::packet::{Refusal, refused};

use super::hex;

const ROOM: i32 = 9;
const OWNER: i32 = 500;
/// When the accounts were as old as the recording says, in seconds.
const THEN: i64 = 1_700_000_000;

fn numbers(row: &[&str]) -> Vec<i32> {
    row.iter().map(|number| number.parse().unwrap()).collect()
}

/// A room and its people, as the recording has them.
struct Scene {
    watch: Watch,
    care: RaidCare,
    /// Whether its owner is in the hotel, and in the room.
    owner: (bool, bool),
    crowd: Vec<(i64, bool)>,
    inside: BTreeSet<i32>,
}

impl Scene {
    fn open(row: &[&str]) -> Self {
        let set = numbers(&row[1..12]);
        let guard = Guard {
            is_on: set[2] == 1,
            sensitivity: set[3],
            bans: set[4] == 1,
            bans_for: set[5],
            keeps_out: set[6] == 1,
            keeps_out_for: set[7],
            keeps_out_from: set[8],
        };
        let crowd = row[12].split(';').map(|line| {
            let parts: Vec<i64> = line.split(',').map(|part| part.parse().unwrap()).collect();
            (parts[0], parts[1] == 1 || parts[2] == 1)
        });
        Self {
            watch: Watch::new(guard, set[9]),
            care: RaidCare {
                is_on: true,
                new_days: set[1],
                quiet: i64::from(set[0].max(10)) * 1000,
            },
            owner: (set[10] > 0, set[10] == 2),
            crowd: crowd.collect(),
            inside: BTreeSet::new(),
        }
    }

    fn visitor(&self, user: i32, now: i64) -> Visitor {
        let (age, is_trusted) = self.crowd[usize::try_from(user).unwrap() - 1];
        Visitor {
            user,
            is_trusted,
            age: age + now.div_euclid(1000) - THEN,
        }
    }

    fn come_or_talk(&mut self, row: &[&str], now: i64) -> Vec<String> {
        let user = row[2].parse().unwrap();
        let visitor = self.visitor(user, now);
        let (crowd, inside) = (self.crowd.clone(), self.inside.clone());
        let known = Scene {
            watch: Watch::default(),
            crowd,
            inside: BTreeSet::new(),
            ..*self
        };
        let look = |user: i32| inside.contains(&user).then(|| known.visitor(user, now));
        let (upshot, answer) = if row[0] == "enter" {
            let upshot = self
                .watch
                .enter((visitor, row[3] == "1"), look, now, &self.care);
            let comes_in = upshot.fate == Fate::Admitted;
            if comes_in {
                self.inside.insert(user);
            }
            (upshot, comes_in)
        } else {
            let upshot = self.watch.say(visitor, look, now, &self.care);
            let is_dropped = upshot.shown_out.contains(&user);
            (upshot, is_dropped)
        };
        let mut told = vec![answer.to_string()];
        told.extend(self.told(&upshot, user, now));
        for user in upshot.shown_out {
            self.inside.remove(&user);
        }
        told
    }

    /// What comes of it, in the words of the recording.
    fn told(&self, upshot: &Upshot, user: i32, now: i64) -> Vec<String> {
        let mut told = Vec::new();
        told.extend(upshot.ended.map(ended));
        if let Some(by) = upshot.began {
            told.push(format!("start:{}:{}", by.name(), now.div_euclid(1000)));
            let is_on = self.watch.guard.is_on;
            if self.owner.0 {
                let alarm = packet::alarm(ROOM, "Zoë's", is_on).unwrap();
                told.push(format!("{OWNER}:P{}", hex(&alarm)));
            }
            if self.owner == (true, true) {
                let look = self.watch.shown(now, &self.care);
                let look = packet::protection(ROOM, &look).unwrap();
                told.push(format!("{OWNER}:P{}", hex(&look)));
            }
        }
        let guard = self.watch.guard;
        let ban = format!("B{}", now.div_euclid(1000) + i64::from(guard.bans_for));
        let refused = |why| format!("E{}", hex(&refused(why).unwrap()));
        let at_the_door = match upshot.fate {
            Fate::Admitted => vec![],
            Fate::KeptOut => vec![refused(Refusal::Raided)],
            Fate::ShownOut if guard.bans => vec![ban.clone(), refused(Refusal::Banned)],
            Fate::ShownOut => vec!["K".to_owned(), "H".to_owned()],
        };
        let mut all: Vec<(i32, Vec<String>)> = Vec::new();
        for &other in &upshot.shown_out {
            all.push((
                other,
                if guard.bans {
                    vec![ban.clone(), "L".to_owned(), refused(Refusal::Banned)]
                } else {
                    vec!["K".to_owned(), "L".to_owned()]
                },
            ));
        }
        all.push((user, at_the_door));
        for (user, words) in all {
            told.extend(words.into_iter().map(|word| format!("{user}:{word}")));
        }
        told
    }
}

fn ended(summary: polaris_server::raid::Summary) -> String {
    format!(
        "end:{}:{}:{}:{}",
        summary.ended, summary.participants, summary.shown_out, summary.kept_out
    )
}

/// The same in an order that says nothing: whoever comes last may be shown out before those inside.
fn sorted(mut told: Vec<String>) -> Vec<String> {
    let user = |line: &String| line.split(':').next().unwrap().parse::<i32>().unwrap_or(0);
    told.sort_by_key(user);
    told
}

fn saved(row: &[&str]) -> (String, String) {
    let codes = [
        Saved::Done,
        Saved::Off,
        Saved::Elsewhere,
        Saved::NotTheirs,
        Saved::Invalid,
        Saved::Unconfirmed,
        Saved::Failed,
    ];
    let code: usize = row[1].parse().unwrap();
    let look = Look {
        guard: Guard {
            is_on: true,
            sensitivity: 2,
            bans: true,
            bans_for: 900,
            keeps_out: true,
            keeps_out_for: 300,
            keeps_out_from: 0,
        },
        is_raided: code.is_multiple_of(2),
        last_raid: 77,
    };
    let there = packet::saved(8, codes[code], &look).unwrap();
    (hex(&there), row[2].to_owned())
}

fn valid(row: &[&str]) -> bool {
    let [sensitivity, action, bans_for, keeps_out_for, keeps_out_from] = numbers(&row[1..6])[..]
    else {
        panic!("{row:?}");
    };
    let guard = Guard {
        sensitivity,
        bans_for,
        keeps_out_for,
        keeps_out_from,
        ..Guard::default()
    };
    Wish { guard, action }.granted().is_some()
}

#[test]
#[ignore = "raids.txt is made, and is still to be put into tests/golden by hand"]
fn raiders_are_kept_out_as_the_emulator_keeps_them_out() {
    let path = std::env::var("POLARIS_RAIDS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/raids.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    assert_eq!(
        hex(&kicked().unwrap()),
        "0000000606400000 0fa8".replace(' ', "")
    );
    hotel_view().unwrap();
    let mut scene: Option<Scene> = None;
    let mut seen = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        let place = format!("line {}: {row:?}", number + 1);
        let when = |column: usize| row[column].parse::<i64>().unwrap();
        let heard = |from: usize| -> Vec<String> {
            let lines = row[from].split(';').filter(|line| !line.is_empty());
            lines.map(str::to_owned).collect()
        };
        match row[0] {
            "room" => {
                scene = Some(Scene::open(&row));
                continue;
            }
            "leave" => {
                let user = row[1].parse().unwrap();
                scene.as_mut().unwrap().inside.remove(&user);
                continue;
            }
            "look" => {
                let scene = scene.as_mut().unwrap();
                let (look, over) = scene.watch.look(when(1), &scene.care);
                let look = packet::protection(ROOM, &look).unwrap();
                assert_eq!(hex(&look), row[2], "{place}");
                assert_eq!(over.map(ended).into_iter().collect::<Vec<_>>(), heard(3));
            }
            "enter" | "chat" => {
                let from = if row[0] == "enter" { 4 } else { 3 };
                let mut told = scene.as_mut().unwrap().come_or_talk(&row, when(1));
                assert_eq!(told.remove(0), row[from], "{place}");
                assert_eq!(sorted(told), sorted(heard(from + 1)), "{place}");
            }
            "close" => {
                let over = scene.take().unwrap().watch.close(when(1));
                let over: Vec<String> = over.map(ended).into_iter().collect();
                assert_eq!(over, heard(2), "{place}");
            }
            "saved" => {
                let (here, there) = saved(&row);
                assert_eq!(here, there, "{place}");
            }
            "may" => {
                let may = packet::may_protect(8, row[1] == "true").unwrap();
                assert_eq!(hex(&may), row[2], "{place}");
            }
            "valid" => assert_eq!(valid(&row).to_string(), row[6], "{place}"),
            // What a save comes to is tried over a connection.
            _ => continue,
        }
        seen += 1;
    }
    assert!(seen > 4000, "{seen}");
}
