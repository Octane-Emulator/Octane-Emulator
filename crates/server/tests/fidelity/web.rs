//! What programs ask for that want the variables of rooms, and what they are told.
//!
//! `tests/golden/wired_web.txt` was written down with rooms that are only made up, as they are [here](Hotel) as well:
//!
//! - `care` begins with new rooms and says what holds: how long a body may be, whether anything is counted, how much may be
//!   asked from an address in ten seconds, with a key in eight and changed in nine, how often an address may be wrong in a
//!   minute, how many things can be wanted at once, how many variables be cleared, and how many there are on a page; whether
//!   the key of room 5 is good for clearing, and the pages that may read an answer;
//! - `>` is a request: when, in thousandths of a second, from where, how, for what, and what is sent along; then its headers;
//! - `<` is how that went, with the headers of the answer in the order of their names, and `=` its body, if there is any.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use polaris_game::furniture::wired::{Holder, WebKey, WebKeys};
use polaris_game::{Held, ItemId, WebCall, WebRoom, WebSort, WebVariable};
use polaris_net::WebRequest;
use polaris_server::Settings;
use polaris_server::wired::api::{Api, ApiCare, Rooms};

const GOLDEN: &str = include_str!("../golden/wired_web.txt");

/// A room that is made up.
#[derive(Debug, Clone)]
struct Fake {
    keys: WebKeys,
    is_owned: bool,
    held: BTreeMap<(&'static str, WebSort, i32), Held>,
    /// What the variables of the room are.
    own: BTreeMap<&'static str, i32>,
}

/// The variables of every such room.
const VARIABLES: [(&str, Holder, bool); 6] = [
    ("points", Holder::User, true),
    ("vip", Holder::User, false),
    ("charge", Holder::Furni, true),
    ("lit", Holder::Furni, false),
    ("score", Holder::Room, true),
    ("Goal_2", Holder::Room, true),
];

/// Who and what is there, and who is not but has something.
const THERE: [(WebSort, i32, &str); 9] = [
    (WebSort::Users, 1, "alice"),
    (WebSort::Users, 2, "bob"),
    (WebSort::Users, 3, "carol"),
    (WebSort::Pets, 1, "rex"),
    (WebSort::Pets, 7, "mia"),
    (WebSort::Bots, 2, "frank"),
    (WebSort::Floor, 40, ""),
    (WebSort::Floor, 44, ""),
    (WebSort::Wall, 41, ""),
];
const AWAY: [(i32, &str); 2] = [(9, "dora"), (8, "b&<b>")];

/// What time it is in all of them.
const NOW: i32 = 3_000;

fn name(variable: &WebVariable) -> &'static str {
    let found = VARIABLES.iter().find(|(name, ..)| *name == variable.name);
    found.unwrap().0
}

impl Fake {
    fn new(read: &str, write: &str, clears: bool) -> Self {
        let key = |sign: &str| WebKey::read(&sign.repeat(WebKey::LENGTH));
        let held = |number, at| Held {
            number,
            since: at,
            changed: at,
        };
        let users = WebSort::Users;
        Self {
            keys: WebKeys {
                read: key(read),
                write: key(write),
                clears,
                ..WebKeys::default()
            },
            is_owned: true,
            held: BTreeMap::from([
                (("points", users, 1), held(Some(30), 1_000)),
                (("points", users, 2), held(Some(10), 1_000)),
                (("points", users, 3), held(Some(30), 2_000)),
                (("points", users, 9), held(Some(-4), 2_000)),
                (("points", users, 8), held(None, 1_500)),
                (("vip", users, 9), held(None, 1_000)),
                (("points", WebSort::Pets, 1), held(Some(5), 1_000)),
                (("points", WebSort::Pets, 7), held(Some(5), 1_000)),
                (("points", WebSort::Bots, 2), held(Some(8), 1_000)),
                (("charge", WebSort::Floor, 40), held(Some(7), 1_000)),
                (("charge", WebSort::Wall, 41), held(Some(2), 1_000)),
                (("lit", WebSort::Floor, 44), held(None, 1_000)),
            ]),
            own: BTreeMap::from([("score", 0), ("Goal_2", 0)]),
        }
    }
}

impl WebRoom for Fake {
    fn keys(&self) -> Option<&WebKeys> {
        Some(&self.keys)
    }

    fn is_owned(&self) -> bool {
        self.is_owned
    }

    fn variables(&self) -> Vec<WebVariable> {
        let all = VARIABLES.iter().zip(100..);
        let all = all.map(|(&(name, holder, has_number), id)| WebVariable {
            id: ItemId::new(id),
            name: name.to_owned(),
            holder,
            has_number,
            has_names: false,
        });
        all.collect()
    }

    fn knows(&self, sort: WebSort, number: i32) -> bool {
        THERE
            .iter()
            .any(|&(own, id, _)| (own, id) == (sort, number))
            || (sort == WebSort::Users && AWAY.iter().any(|&(id, _)| id == number))
    }

    fn name_of(&self, sort: WebSort, number: i32) -> Option<String> {
        let found = THERE
            .iter()
            .find(|&&(own, id, _)| (own, id) == (sort, number));
        found.map(|(.., name)| (*name).to_owned())
    }

    fn value_of(&self, variable: &WebVariable, sort: WebSort, number: i32) -> Option<Held> {
        self.held.get(&(name(variable), sort, number)).copied()
    }

    fn holders(&self, variable: &WebVariable, sort: WebSort) -> Vec<(i32, Held)> {
        let held = self.held.iter();
        let held = held.filter(|((own, of, _), _)| (*own, *of) == (name(variable), sort));
        held.map(|((.., number), held)| (*number, *held)).collect()
    }

    fn value_for_room(&self, variable: &WebVariable) -> Held {
        Held {
            number: self.own.get(name(variable)).copied(),
            since: 0,
            changed: NOW,
        }
    }

    fn give(&mut self, variable: &WebVariable, sort: WebSort, number: i32, value: Option<i32>) {
        let held = Held {
            number: value,
            since: NOW,
            changed: NOW,
        };
        self.held.insert((name(variable), sort, number), held);
    }

    fn change(&mut self, variable: &WebVariable, sort: WebSort, number: i32, value: i32) {
        let held = self.held.get_mut(&(name(variable), sort, number)).unwrap();
        (held.number, held.changed) = (Some(value), NOW);
    }

    fn remove(&mut self, variable: &WebVariable, sort: WebSort, number: i32) {
        self.held.remove(&(name(variable), sort, number));
    }

    fn change_for_room(&mut self, variable: &WebVariable, value: i32) {
        self.own.insert(name(variable), value);
    }

    fn clear(&mut self, variable: &WebVariable) -> usize {
        if variable.holder == Holder::Room {
            self.own.insert(name(variable), 0);
            return 1;
        }
        let before = self.held.len();
        self.held.retain(|(own, ..), _| *own != name(variable));
        before - self.held.len()
    }
}

/// Rooms 5, 7 and 8 are open, and room 6 is not until somebody asks for something there. The box in room 7 is not of
/// whoever has the room, and that in room 8 has no key for changing things.
#[derive(Debug)]
struct Hotel {
    open: Mutex<BTreeMap<i32, Fake>>,
    closed: Mutex<Option<Fake>>,
}

impl Hotel {
    fn new(clears: bool) -> Self {
        let not_theirs = Fake {
            is_owned: false,
            ..Fake::new("r", "w", true)
        };
        Self {
            open: Mutex::new(BTreeMap::from([
                (5, Fake::new("r", "w", clears)),
                (7, not_theirs),
                (8, Fake::new("r", "", false)),
            ])),
            closed: Mutex::new(Some(Fake::new("s", "x", true))),
        }
    }
}

impl Rooms for Hotel {
    fn call(&self, room: i32, call: WebCall) {
        if let Some(room) = self.open.lock().unwrap().get_mut(&room) {
            call.see_to(room);
        }
    }

    fn open(&self, room: i32, call: WebCall) {
        let opened = self.closed.lock().unwrap().take().unwrap();
        self.open.lock().unwrap().insert(room, opened);
        self.call(room, call);
    }

    fn stored_keys(&self, room: i32) -> Vec<WebKeys> {
        let closed = self.closed.lock().unwrap();
        let keys = closed
            .iter()
            .filter(|_| room == 6)
            .map(|room| room.keys.clone());
        keys.collect()
    }

    fn names(&self, users: &[i32]) -> BTreeMap<i32, String> {
        let known = AWAY.iter().filter(|(id, _)| users.contains(id));
        known.map(|&(id, name)| (id, name.to_owned())).collect()
    }

    fn called(&self, name: &str) -> Option<i32> {
        let people = THERE.iter().filter(|(sort, ..)| *sort == WebSort::Users);
        let people = people.map(|&(_, id, name)| (id, name)).chain(AWAY);
        let mut people = people.filter(|(_, own)| *own == name);
        people.next().map(|(id, _)| id)
    }
}

fn care(line: &str) -> (ApiCare, bool) {
    let words: Vec<&str> = line.splitn(11, ' ').collect();
    let names = [
        "wired.api.max_payload_bytes",
        "wired.api.rate_limit.enabled",
        "wired.api.rate_limit.per_ip",
        "wired.api.rate_limit.per_key",
        "wired.api.rate_limit.room_writes",
        "wired.api.auth_fail.max",
        "wired.api.batch.max",
        "wired.api.bulk_delete.max",
        "wired.api.page_size.max",
    ];
    let settings = names.into_iter().zip(words.iter().copied());
    let settings = settings.chain([
        ("wired.api.enabled", "1"),
        ("wired.api.rate_limit.per_key.window_ms", "8000"),
        ("wired.api.rate_limit.room_writes.window_ms", "9000"),
        ("wired.api.auth_fail.block_ms", "30000"),
        ("wired.api.cors.origins", words[10]),
    ]);
    let settings = settings.map(|(name, value)| (name.to_owned(), value.to_owned()));
    (
        ApiCare::new(&Settings::new(settings.collect())),
        words[9] == "1",
    )
}

/// What somebody asks, and when.
fn request(line: &str) -> (WebRequest, Duration) {
    let (asked, headers) = line.split_once('\t').unwrap();
    let words: Vec<&str> = asked.split(' ').collect();
    let [at, address, method, target, body] = words[..] else {
        panic!("what is this: {line}");
    };
    let mut request = WebRequest::new(method, target, address.parse().unwrap(), Vec::new());
    for header in headers.split('\t').filter(|header| !header.is_empty()) {
        let (name, value) = header.split_once('=').unwrap();
        request = request.with_header(name, value);
    }
    if body != "-" {
        let byte = |at| u8::from_str_radix(&body[at..at + 2], 16).unwrap();
        request.body = (0..body.len()).step_by(2).map(byte).collect();
    }
    (request, Duration::from_millis(at.parse().unwrap()))
}

#[test]
fn programs_are_told_the_same() {
    let mut api = None;
    let (mut asked, mut faults) = (0, Vec::new());
    let mut lines = GOLDEN.lines().enumerate().peekable();
    while let Some((number, line)) = lines.next() {
        if line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("care ") {
            let (care, clears) = care(rest);
            api = Some(Api::new(care, Hotel::new(clears)));
            continue;
        }
        let (request, now) = request(line.strip_prefix("> ").unwrap());
        let reply = api.as_ref().unwrap().answer(&request, now);
        let mut theirs = lines.next().unwrap().1.to_owned();
        if let Some((_, body)) = lines.next_if(|(_, line)| line.starts_with("= ")) {
            theirs = format!("{theirs}\n{body}");
        }
        let mut headers = reply.headers;
        headers.sort();
        let headers = headers
            .iter()
            .map(|(name, value)| format!("\t{name}={value}"));
        let headers: String = headers.collect();
        let mut ours = format!("< {}{headers}", reply.status);
        if !reply.body.is_empty() {
            ours = format!("{ours}\n= {}", String::from_utf8(reply.body).unwrap());
        }
        asked += 1;
        if ours != theirs {
            faults.push(format!(
                "line {}\n{line}\nours\n{ours}\ntheirs\n{theirs}\n",
                number + 1
            ));
        }
    }
    assert!(
        faults.is_empty(),
        "{} faults\n{}",
        faults.len(),
        faults.join("\n")
    );
    assert!(asked > 300, "only {asked}");
}
