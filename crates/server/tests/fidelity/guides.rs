//! Guides and guardians, held to what the emulator's own manager does.

use std::collections::BTreeMap;

use polaris_server::guide::packet::{Receipt, may_not_report, news, reported, room_of};
use polaris_server::guide::{
    Effect, GuideCare, Guides, News, Past, Request, Suspect, TooSoon, Vote, Who, packet,
};
use polaris_server::moderation::Line;
use polaris_server::moderation::packet::{call_taken, may_report};

use super::hex;

const TIMEZONE: &str = "Europe/Amsterdam";
const ROOM: (i32, &str) = (9, "Café");

/// The hotel of the recording: who came in as what, and whether they are in the room.
struct Scene {
    guides: Guides<i32>,
    people: BTreeMap<i32, (i32, bool)>,
    now: i64,
}

fn name(user: i32) -> String {
    format!("Zoë-{user}")
}

fn figure(user: i32) -> String {
    format!("hd-180-{user}")
}

fn told(key: i32, heard: &News<i32>) -> String {
    let people = match heard {
        News::Begun { newcomer, guide } => [newcomer.user, guide.user],
        _ => [0, 0],
    };
    let people = people.map(|user| (name(user), figure(user)));
    let people = [&people[0], &people[1]].map(|(name, figure)| (&**name, &**figure));
    format!("{key}:{}", hex(&news(heard, people, TIMEZONE).unwrap()))
}

fn all(effects: Vec<Effect<i32>>) -> Vec<String> {
    let written = |effect| match effect {
        Effect::Tell(key, heard) => told(key, &heard),
        Effect::Counts(who, what) => format!("+{},{what}", who.key),
        Effect::Remember(past) => remembered(&past),
        Effect::Forward { by, whom } => {
            format!("T9,{},{},{},{},0,", by.0, by.1, whom.0, whom.1)
        }
    };
    effects.into_iter().map(written).collect()
}

impl Scene {
    fn open(row: &[&str]) -> Self {
        let set: Vec<i32> = row[2..]
            .iter()
            .map(|number| number.parse().unwrap())
            .collect();
        Self {
            guides: Guides::new(GuideCare {
                to_accept: set[0],
                most: set[1],
                resends: set[2],
                votes: set[3],
                pause: set[4],
            }),
            people: BTreeMap::new(),
            now: row[1].parse().unwrap(),
        }
    }

    fn who(&self, key: i32) -> Who<i32> {
        let user = self.people[&key].0;
        Who { key, user }
    }

    fn go_on_duty(&mut self, who: Who<i32>, row: &[&str]) -> Vec<String> {
        let is = |place: usize| row[place] == "1";
        if !is(2) {
            let effects = self.guides.go_off_duty(who);
            return all(effects);
        }
        if who.user == 11 {
            return Vec::new();
        }
        let guides = who.user != 12;
        let does = (is(3) && guides, is(4) && guides);
        let judges = is(5) && who.user != 12 && who.user != 10;
        let effects = self.guides.go_on_duty(who, does, judges);
        all(effects)
    }

    fn report(&mut self, who: Who<i32>, text: &str) -> Vec<String> {
        let (other, effects) = self.guides.report(who, self.now);
        let mut told = all(effects);
        if let Some(other) = other {
            let (user, whom) = (who.user, other.user);
            told.push(format!(
                "T5,{user},{},{whom},{},0,{text}",
                name(user),
                name(whom)
            ));
            told.push(format!("{}:{}", who.key, hex(&call_taken("").unwrap())));
            for key in [who.key, other.key] {
                told.push(self::told(key, &News::Detached));
                told.push(self::told(key, &News::Ended(true)));
            }
        }
        told
    }

    fn accuse(&mut self, who: Who<i32>, row: &[&str]) -> Vec<String> {
        let whom = self.who(row[2].parse().unwrap());
        let lines = row[3].split('|').filter(|line| !line.is_empty());
        let lines: Vec<Line> = lines
            .map(|line| {
                let mut parts = line.splitn(3, ',');
                Line {
                    at: parts.next().unwrap().parse().unwrap(),
                    user: parts.next().unwrap().parse().unwrap(),
                    text: parts.next().unwrap().to_owned(),
                    ..Line::default()
                }
            })
            .collect();
        let mut told = Vec::new();
        let receipt = if self.guides.is_on_trial(whom.key) {
            Receipt::Known
        } else if lines.is_empty() {
            Receipt::NoChat
        } else {
            let suspect = Suspect {
                who: whom,
                name: name(whom.user),
                figure: figure(whom.user),
                room: ROOM.1.to_owned(),
            };
            let by = (who, name(who.user));
            let effects = self.guides.accuse(by, suspect, lines, self.now);
            told = all(effects);
            Receipt::Taken
        };
        told.push(format!("{}:{}", who.key, hex(&reported(receipt).unwrap())));
        told
    }

    fn may_report(&self, key: i32) -> Vec<String> {
        let packet = match self.guides.reported_by(key, self.now) {
            Ok(None) => may_report(),
            Ok(Some(pending)) => may_not_report(Some(&pending)),
            Err(TooSoon) => may_not_report(None),
        };
        vec![format!("{key}:{}", hex(&packet.unwrap()))]
    }

    fn visit(&self, key: i32) -> Vec<String> {
        let newcomer = self.guides.newcomer_of(key);
        let room = newcomer.map(|newcomer| self.people[&newcomer.key].1);
        let room = room.map(|is_in| room_of(if is_in { ROOM.0 } else { 0 }).unwrap());
        room.map(|packet| format!("{key}:{}", hex(&packet)))
            .into_iter()
            .collect()
    }

    fn invite(&self, key: i32) -> Vec<String> {
        let both = self.guides.both(key).filter(|_| self.people[&key].1);
        let both = both.into_iter().flatten();
        both.map(|one| {
            let packet = packet::invited(ROOM.0, ROOM.1).unwrap();
            format!("{}:{}", one.key, hex(&packet))
        })
        .collect()
    }

    /// What comes of a line of the recording.
    fn play(&mut self, row: &[&str]) -> Vec<String> {
        if row[0] == "wait" {
            self.now = row[1].parse().unwrap();
            let effects = self.guides.ring(self.now);
            return all(effects);
        }
        if row[0] == "tidy" {
            let effects = self.guides.tidy(self.now);
            let mut told = all(effects);
            told.sort_unstable();
            return told;
        }
        let key: i32 = row[1].parse().unwrap();
        if row[0] == "in" {
            let user = row[2].parse().unwrap();
            self.people.insert(key, (user, row[3] == "1"));
            return Vec::new();
        }
        if row[0] == "moves" {
            self.people.get_mut(&key).unwrap().1 = row[2] == "1";
            return Vec::new();
        }
        let who = self.who(key);
        let (now, says_yes) = (self.now, row[2] == "1");
        let guides = &mut self.guides;
        let effects = match row[0] {
            "duty" => return self.go_on_duty(who, row),
            "report" => return self.report(who, row[2]),
            "accuse" => return self.accuse(who, row),
            "may" => return self.may_report(key),
            "visit" => return self.visit(key),
            "invite" => return self.invite(key),
            "help" => {
                let text = row[3].trim().replace("bad", "b*d");
                let kind = row[2].parse().unwrap();
                let text = text.chars().take(255).collect();
                guides.ask_for_help(who, Request { kind, text }, now)
            }
            "say" => {
                let text = row[2].trim().replace("bad", "b*d");
                if text.is_empty() || !guides.may_say(who, now) {
                    return Vec::new();
                }
                guides.say(who, &text)
            }
            "answer" => guides.answer_newcomer(who, says_yes, now),
            "types" => guides.types(who, says_yes),
            "close" => guides.close(who, now),
            "recommend" => guides.recommend(who, says_yes),
            "cancel" => guides.cancel(who, now),
            "judge" => guides.answer_call(who, says_yes, now),
            "vote" => match Vote::given(row[2].parse().unwrap()) {
                Some(vote) => guides.vote(who, vote, now),
                None => return Vec::new(),
            },
            "shut" => guides.close_case(who),
            "out" => guides.leave(who, now),
            other => panic!("nobody knows what {other} is"),
        };
        all(effects)
    }
}

fn remembered(past: &Past) -> String {
    let recommends = match past.recommends {
        None => "unknown",
        Some(true) => "yes",
        Some(false) => "no",
    };
    format!(
        "R{},{},{recommends},{},{},{},{}",
        past.guide, past.newcomer, past.since, past.until, past.messages, past.text
    )
}

#[test]
#[ignore = "guides.txt is made, and is still to be put into tests/golden by hand"]
fn guides_and_guardians_do_what_the_emulator_has_them_do() {
    let path = std::env::var("POLARIS_GUIDES_GOLDEN")
        .unwrap_or_else(|_| "tests/golden/guides.txt".to_owned());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut scene = None;
    let mut answers = 0;
    for (number, line) in golden.lines().enumerate().skip(1) {
        let row: Vec<&str> = line.split('\t').collect();
        if row[0] == "hotel" {
            scene = Some(Scene::open(&row));
            continue;
        }
        let told = scene.as_mut().unwrap().play(&row).join(";");
        if !matches!(row[0], "in" | "moves") {
            assert_eq!(told, *row.last().unwrap(), "line {}: {line}", number + 1);
            answers += 1;
        }
    }
    assert!(answers > 5000, "only {answers}");
}
