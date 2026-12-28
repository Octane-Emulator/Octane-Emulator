//! What a client shows beside people and furniture, by all it has been told of that.
//!
//! In which packets it is told does not matter for that, and is not in any recording. Nor is whether something is said to be
//! there from now on, for that goes by how often clients are told; the tests of the game have that.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use polaris_protocol::PacketReader;

/// The packets that change it: of what things look like, of which of them are gone, and the same of what is shown.
pub(crate) const FACES: u16 = 9473;
const FACES_GONE: u16 = 9474;
const READINGS: u16 = 9475;
pub(crate) const READINGS_GONE: u16 = 9476;

/// All that is shown, each by a name of its own.
#[derive(Debug, Clone, Default)]
pub(crate) struct Screen {
    shown: BTreeMap<String, String>,
    /// What was shown when somebody asked last.
    before: BTreeMap<String, String>,
}

fn number(body: &mut PacketReader<'_>) -> i32 {
    body.read_i32().unwrap()
}

fn long(body: &mut PacketReader<'_>) -> i64 {
    let high = i64::from(number(body)) << 32;
    high | i64::from(number(body).cast_unsigned())
}

fn is_so(body: &mut PacketReader<'_>) -> bool {
    body.read_bool().unwrap()
}

/// The words that go with something, each after what it is for.
fn notes(body: &mut PacketReader<'_>, all: &mut String) {
    for _ in 0..number(body) {
        let what = body.read_string().unwrap();
        let word = body.read_string().unwrap();
        write!(all, " {what}={word}").unwrap();
    }
}

impl Screen {
    /// Takes note of one of those packets. `who` says whom the recording has for the number of somebody.
    pub(crate) fn note(
        &mut self,
        header: u16,
        body: &mut PacketReader<'_>,
        who: impl Fn(i32) -> i32,
    ) {
        let count = |body: &mut PacketReader<'_>| 0..number(body);
        match header {
            FACES => {
                for _ in count(body) {
                    let id = number(body);
                    let mut face = i32::from(is_so(body)).to_string();
                    for _ in 0..2 {
                        write!(face, " {}", number(body)).unwrap();
                    }
                    write!(face, " {}", i32::from(is_so(body))).unwrap();
                    for _ in 0..6 {
                        write!(face, " {}", number(body)).unwrap();
                    }
                    for _ in 0..2 {
                        write!(face, " {}", long(body)).unwrap();
                    }
                    notes(body, &mut face);
                    self.shown.insert(format!("face:{id}"), face);
                }
            }
            FACES_GONE => {
                for _ in count(body) {
                    let id = number(body);
                    self.shown.remove(&format!("face:{id}"));
                    let of_it = format!("{id}|");
                    self.shown.retain(|name, _| !name.starts_with(&of_it));
                }
            }
            READINGS => {
                if is_so(body) {
                    self.shown.retain(|name, _| name.starts_with("face:"));
                }
                for _ in count(body) {
                    let name = body.read_string().unwrap().into_owned();
                    is_so(body);
                    let name = if is_so(body) {
                        format!("{name}|u|{}", who(number(body)))
                    } else {
                        format!("{name}|f|{}", number(body))
                    };
                    let (face, _) = name.split_once('|').unwrap();
                    let is_known = self.shown.contains_key(&format!("face:{face}"));
                    assert!(is_known, "nobody has said what {name} looks like");
                    let mut reading = long(body).to_string();
                    if is_so(body) {
                        let (least, most) = (long(body), long(body));
                        write!(reading, " {least}..{most}").unwrap();
                    }
                    notes(body, &mut reading);
                    self.shown.insert(name, reading);
                }
            }
            READINGS_GONE => {
                for _ in count(body) {
                    let name = body.read_string().unwrap();
                    let (of, id) = name.rsplit_once('|').unwrap();
                    let name = if of.ends_with("|u") {
                        format!("{of}|{}", who(id.parse().unwrap()))
                    } else {
                        name.clone().into_owned()
                    };
                    // What an extra showed has gone with that, and is told to be gone after it.
                    let (face, _) = name.split_once('|').unwrap();
                    let is_known = self.shown.contains_key(&format!("face:{face}"));
                    let was_there = self.shown.remove(&name).is_some();
                    assert!(was_there || !is_known, "{name} was not there");
                }
            }
            _ => panic!("nothing of that is shown"),
        }
    }

    /// What is not as it was when this was last asked.
    pub(crate) fn news(&mut self) -> Vec<String> {
        let mut names: Vec<&String> = self.before.keys().chain(self.shown.keys()).collect();
        names.sort_unstable();
        names.dedup();
        let news = names.into_iter().filter_map(|name| {
            let now = self.shown.get(name);
            let now_in_words = now.map_or("gone", String::as_str);
            (self.before.get(name) != now).then(|| format!("{name} {now_in_words}"))
        });
        let news = news.collect();
        self.before = self.shown.clone();
        news
    }
}
