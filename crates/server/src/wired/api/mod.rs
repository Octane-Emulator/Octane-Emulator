//! The variables of rooms, for programs that ask for them over the web.
//!
//! Whoever has a room can put a box in it that has [keys](polaris_game::furniture::wired::WebKeys), and give those to programs
//! that read what variables there are or change them. The hotel has to have this switched on.
//!
//! - `boxes` is who can have such a box, and how the database has it.
//! - `route` says what can be asked by which path, and `json` how things are said.
//! - `settings` is what the hotel says about all that, and `limits` counts how much is asked.
//! - `keys` says who is let at a room.
//! - `work` is what comes of it in the room, and `refusal` what is wrong if nothing does.
//!
//! A request has a thread of its own that may wait, as at the [reception](crate::reception). It first looks whether anybody is
//! to be listened to, and then sends the rest [into the room](polaris_game::WebCall). A room that nobody is in is opened for
//! it, if the key is one of those the database has for a box in there. The room closes by itself after a while, as it does
//! when everybody has left.

pub(crate) mod boxes;
mod json;
mod keys;
mod limits;
mod refusal;
mod route;
mod settings;
mod work;

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::net::IpAddr;
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use polaris_game::furniture::wired::WebKeys;
use polaris_game::{WebCall, WebRoom};
use polaris_net::{WebReply, WebRequest};
use serde::Serialize;

pub use boxes::Enough;
pub use route::handles;
pub use settings::{Allowance, ApiCare};

use keys::{Access, Bunch};
use limits::{Left, Limits};
use refusal::Refusal;
use route::{Endpoint, Level, Route, Subject};
use work::{Answer, Lookup, Work, Worker};

/// What all of this is, for programs that read such things, and for people.
const DOCUMENT: &str = include_str!("api.json");
const PAGE: &str = include_str!("api.html");

/// How long a room may take to answer, and how long one that has to be opened first.
const PATIENCE: Duration = Duration::from_secs(5);
const LONG_PATIENCE: Duration = Duration::from_secs(20);

/// For how many thousandths of a second it is known which keys the database has of a room, and of how many rooms.
const KEYS_KNOWN_FOR: u64 = 10_000;
const MOST_KNOWN: usize = 16_384;

/// How many things can be asked by after a `?`. What comes after that is not read.
const MOST_QUERIES: usize = 16;

/// Names after a `?` that somebody may think a key goes by. Whatever stands in an address may be written down on its way.
const NAMES_OF_KEYS: [&str; 16] = [
    "key",
    "apikey",
    "api_key",
    "api-key",
    "access_token",
    "token",
    "readkey",
    "writekey",
    "read_key",
    "write_key",
    "read-key",
    "write-key",
    "authorization",
    "x-api-key",
    "x-wired-read-key",
    "x-wired-write-key",
];

/// The rooms of a hotel, as far as programs get at them. Whoever calls any of this waits.
pub trait Rooms: fmt::Debug + Send + Sync {
    /// Sends a call into a room that is open. If it is not, the call is dropped.
    fn call(&self, room: i32, call: WebCall);

    /// Opens a room for a call. If that cannot be, the call is dropped.
    fn open(&self, room: i32, call: WebCall);

    /// The keys the database has for the boxes in a room.
    fn stored_keys(&self, room: i32) -> Vec<WebKeys>;

    /// What some users are called.
    fn names(&self, users: &[i32]) -> BTreeMap<i32, String>;

    /// Who is called this.
    fn called(&self, name: &str) -> Option<i32>;
}

/// Somebody who asks something, once it is clear what.
struct Request {
    route: &'static Route,
    subject: Subject,
    query: Vec<(String, String)>,
    body: Vec<u8>,
    keys: Bunch,
    address: IpAddr,
    care: Arc<ApiCare>,
    limits: Arc<Limits>,
    /// The time as limits count it.
    now: u64,
}

/// What a room says of a request, and how much is left to whoever asks.
type Said = (Result<Work, Refusal>, Option<Left>);

/// What is known before a request goes into a room: how much is left with the key, if that was counted already, and who is
/// called what was asked for, if that was looked up.
#[derive(Debug, Clone, Copy, Default)]
struct Known {
    is_counted: bool,
    left: Option<Left>,
    found: Lookup,
}

impl Request {
    fn query(&self, name: &str) -> Option<&str> {
        let found = self.query.iter().find(|(own, _)| own == name);
        found.map(|(_, value)| value.as_str())
    }

    /// Somebody is wrong about a key.
    fn fail(&self) -> Refusal {
        self.limits.failed(self.address, &self.care, self.now);
        Refusal::KeyInvalid
    }

    fn count_key(&self) -> Result<Option<Left>, Refusal> {
        let key = (self.subject.room, self.keys.mark());
        self.limits.ask_with(key, &self.care, self.now)
    }

    /// Whether the keys are good for what is wanted in this room, and what they are good for.
    fn admit(&self, room: &dyn WebRoom, known: Known) -> Result<(Access, Option<Left>), Refusal> {
        let keys = room.keys();
        let access = keys.and_then(|keys| self.keys.open(keys));
        let access = access.ok_or_else(|| self.fail())?;
        let left = if known.is_counted {
            known.left
        } else {
            self.count_key()?
        };
        if !room.is_owned() {
            return Err(Refusal::Off);
        }
        let level = self.route.level;
        if matches!(level, Level::Write | Level::Clear) && access != Access::Write {
            return Err(Refusal::KeyMissing);
        }
        if level == Level::Clear && !keys.is_some_and(|keys| keys.clears) {
            return Err(Refusal::MayNotClear);
        }
        Ok((access, left))
    }

    /// Does what is wanted, in the room.
    fn run(&self, room: &mut dyn WebRoom, known: Known) -> Said {
        let (access, left) = match self.admit(room, known) {
            Ok(admitted) => admitted,
            Err(refusal) => return (Err(refusal), None),
        };
        let mut worker = Worker {
            variables: room.variables(),
            room,
            request: self,
            may_write: access == Access::Write,
        };
        (worker.work(known.found), left)
    }
}

/// The keys the database has for the boxes in a room, and when they were looked up.
type Stored = (u64, Arc<[WebKeys]>);

/// Answers programs that want the variables of rooms.
#[derive(Debug)]
pub struct Api<R> {
    care: Arc<ApiCare>,
    limits: Arc<Limits>,
    rooms: R,
    /// The keys of rooms that were not open, and when they were looked up.
    stored: Mutex<HashMap<i32, Stored>>,
}

/// What a program is told that gets nothing.
#[derive(Serialize)]
struct Wrong {
    error: &'static str,
}

/// An answer that is not sealed yet: how it went, what it is, and headers of its own.
struct Draft {
    status: u16,
    kind: Option<&'static str>,
    body: Vec<u8>,
    headers: Vec<(&'static str, String)>,
}

const JSON: &str = "application/json; charset=utf-8";

impl Draft {
    const fn empty(status: u16) -> Self {
        Self {
            status,
            kind: None,
            body: Vec::new(),
            headers: Vec::new(),
        }
    }

    fn json(status: u16, what: &impl Serialize) -> Self {
        Self {
            kind: Some(JSON),
            body: serde_json::to_vec(what).unwrap_or_default(),
            ..Self::empty(status)
        }
    }

    fn of(answer: &Answer) -> Self {
        if *answer == Answer::Done {
            Self::empty(204)
        } else {
            Self::json(200, answer)
        }
    }

    /// With how much is left to whoever asks.
    fn with(mut self, left: Option<Left>) -> Self {
        if let Some(left) = left {
            self.headers.extend([
                ("X-RateLimit-Limit", left.most.to_string()),
                ("X-RateLimit-Remaining", left.more.to_string()),
                ("X-RateLimit-Reset", left.seconds.to_string()),
            ]);
        }
        self
    }

    fn refused(refusal: &Refusal, left: Option<Left>) -> Self {
        let wrong = Wrong {
            error: refusal.code(),
        };
        let mut draft = Self::json(refusal.status(), &wrong);
        match refusal {
            Refusal::TooMany { seconds, most } => {
                let seconds = seconds.to_string();
                draft.headers.push(("Retry-After", seconds.clone()));
                if let Some(most) = most {
                    draft.headers.push(("X-RateLimit-Limit", most.to_string()));
                }
                draft
                    .headers
                    .push(("X-RateLimit-Remaining", "0".to_owned()));
                draft.headers.push(("X-RateLimit-Reset", seconds));
                draft
            }
            Refusal::Method(methods) => {
                draft.headers.push(("Allow", methods.clone()));
                draft.with(left)
            }
            _ => draft.with(left),
        }
    }
}

impl<R: Rooms> Api<R> {
    /// One for a hotel with these rooms.
    #[must_use]
    pub fn new(care: ApiCare, rooms: R) -> Self {
        Self {
            care: Arc::new(care),
            limits: Arc::default(),
            rooms,
            stored: Mutex::default(),
        }
    }

    /// Answers a request, `now` being any time that only goes on.
    pub fn answer(&self, request: &WebRequest, now: Duration) -> WebReply {
        let now = u64::try_from(now.as_millis()).unwrap_or(u64::MAX);
        let draft = if !self.care.is_on {
            Draft::refused(&Refusal::Nowhere, None)
        } else if request.method == "OPTIONS" {
            return self.preflight(request);
        } else {
            let mut left = None;
            let answered = self.handle(request, now, &mut left);
            answered.unwrap_or_else(|refusal| Draft::refused(&refusal, left))
        };
        let mut headers = draft.headers;
        let reader = self.reader(request);
        if let Some(page) = reader {
            headers.push(("Access-Control-Allow-Origin", page.to_owned()));
            let shown = "Retry-After, X-RateLimit-Limit, X-RateLimit-Remaining, X-RateLimit-Reset";
            headers.push(("Access-Control-Expose-Headers", shown.to_owned()));
        }
        if let Some(kind) = draft.kind {
            headers.push(("Content-Type", kind.to_owned()));
        }
        seal(draft.status, headers, reader, draft.body)
    }

    /// The page that may read an answer.
    fn reader<'a>(&self, request: &'a WebRequest) -> Option<&'a str> {
        let page = request.header("origin");
        self.care.reader(Some(page).filter(|page| !page.is_empty()))
    }

    /// Tells a browser whether a page may ask.
    fn preflight(&self, request: &WebRequest) -> WebReply {
        let reader = self.reader(request);
        let mut headers = Vec::new();
        if let Some(page) = reader {
            let keys = "X-Wired-Read-Key, X-Wired-Write-Key, Authorization, X-Api-Key, Content-Type, Accept";
            headers.extend([
                ("Access-Control-Allow-Origin", page.to_owned()),
                (
                    "Access-Control-Allow-Methods",
                    "GET, PUT, PATCH, DELETE, POST, OPTIONS".to_owned(),
                ),
                ("Access-Control-Allow-Headers", keys.to_owned()),
                ("Access-Control-Max-Age", "600".to_owned()),
            ]);
        }
        seal(204, headers, reader, Vec::new())
    }

    /// Does what is asked for. `left` is how much is left to whoever asks, as far as that is known.
    fn handle(
        &self,
        request: &WebRequest,
        now: u64,
        left: &mut Option<Left>,
    ) -> Result<Draft, Refusal> {
        self.limits.check(request.address, now)?;
        *left = self.limits.ask(request.address, &self.care, now)?;
        if request.body.len() > self.care.longest_body {
            return Err(Refusal::TooLong);
        }
        let path = decoded(&request.path, false).ok_or(Refusal::Nowhere)?;
        let parts = route::parts(&path)?;
        let route = route::find(&request.method, &parts)?;
        let query = queries(&request.query).ok_or(Refusal::Request)?;
        if route.level == Level::Open {
            if !query.is_empty() {
                return Err(Refusal::Request);
            }
            return Ok(document(route.endpoint).with(*left));
        }
        let subject = Subject::read(route, &parts)?;
        check(request, route, &query)?;
        let keys = Bunch::read(|name| request.header(name));
        let keys = keys.inspect_err(|_| self.limits.failed(request.address, &self.care, now))?;
        let request = Arc::new(Request {
            route,
            subject,
            query,
            body: request.body.clone(),
            keys,
            address: request.address,
            care: Arc::clone(&self.care),
            limits: Arc::clone(&self.limits),
            now,
        });
        let mut answer = self.ask(&request, left)?;
        let strangers = answer.strangers();
        if !strangers.is_empty() {
            answer.introduce(&self.rooms.names(&strangers));
        }
        Ok(Draft::of(&answer).with(*left))
    }

    /// Has the room see to a request, which is opened for that if it has to be.
    fn ask(&self, request: &Arc<Request>, left: &mut Option<Left>) -> Result<Answer, Refusal> {
        let mut known = Known::default();
        loop {
            let (said, own) = self.send(request, &mut known)?;
            // Once the key is known it is what counts.
            *left = own.or(*left);
            match said? {
                Work::Answer(answer) => return Ok(answer),
                Work::WhoIs(name) => {
                    // Whoever is still not known then is nobody.
                    let found = self.rooms.called(&name);
                    known = Known {
                        is_counted: true,
                        left: own,
                        found: found.map_or(Lookup::Nobody, Lookup::Somebody),
                    };
                }
            }
        }
    }

    fn send(&self, request: &Arc<Request>, known: &mut Known) -> Result<Said, Refusal> {
        let room = request.subject.room;
        let (call, answer) = calling(request, *known);
        self.rooms.call(room, call);
        match answer.recv_timeout(PATIENCE) {
            Ok(said) => return Ok(said),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return Err(Refusal::Trouble),
            // It is not open.
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {}
        }
        // It is only opened for somebody who has a key of it.
        let boxes = self.stored_keys(room, request.now);
        if !boxes.iter().any(|own| request.keys.open(own).is_some()) {
            return Err(request.fail());
        }
        if !known.is_counted {
            known.left = request.count_key()?;
            known.is_counted = true;
        }
        let (call, answer) = calling(request, *known);
        self.rooms.open(room, call);
        answer
            .recv_timeout(LONG_PATIENCE)
            .map_err(|_| Refusal::Trouble)
    }

    /// The keys the database has for the boxes in a room, which are looked up again after a while.
    fn stored_keys(&self, room: i32, now: u64) -> Arc<[WebKeys]> {
        let is_fresh = |at: u64| now.saturating_sub(at) < KEYS_KNOWN_FOR;
        let mut stored = self.stored.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, keys)) = stored.get(&room).filter(|(at, _)| is_fresh(*at)) {
            return Arc::clone(keys);
        }
        drop(stored);
        let keys: Arc<[WebKeys]> = self.rooms.stored_keys(room).into();
        stored = self.stored.lock().unwrap_or_else(PoisonError::into_inner);
        if stored.len() >= MOST_KNOWN {
            stored.retain(|_, (at, _)| is_fresh(*at));
        }
        if stored.len() < MOST_KNOWN {
            stored.insert(room, (now, Arc::clone(&keys)));
        }
        keys
    }
}

/// A call that sees to a request, and where its answer comes out.
fn calling(request: &Arc<Request>, known: Known) -> (WebCall, Receiver<Said>) {
    let (sender, answer) = sync_channel(1);
    let request = Arc::clone(request);
    let call = WebCall::new(move |room| {
        // Whoever asked may have given up.
        sender.try_send(request.run(room, known)).ok();
    });
    (call, answer)
}

/// Whether a request has nothing with it that should not be there.
fn check(request: &WebRequest, route: &Route, query: &[(String, String)]) -> Result<(), Refusal> {
    let is_key = |name: &str| {
        let mut names = NAMES_OF_KEYS.iter();
        names.any(|key| name.eq_ignore_ascii_case(key))
    };
    let is_twice = |(index, (name, _)): (usize, &(String, String))| {
        query.iter().skip(index + 1).any(|(other, _)| other == name)
    };
    let is_known = |name: &str| route.queries().contains(&name);
    let is_wrong = query
        .iter()
        .any(|(name, _)| is_key(name) || !is_known(name))
        || query.iter().enumerate().any(is_twice);
    let kind = request.header("content-type").to_lowercase();
    let is_fine = if matches!(route.method, "PUT" | "PATCH" | "POST") {
        kind.starts_with("application/json")
    } else {
        request.body.is_empty()
    };
    if is_wrong || !is_fine {
        Err(Refusal::Request)
    } else {
        Ok(())
    }
}

/// What all of this is.
fn document(endpoint: Endpoint) -> Draft {
    if endpoint == Endpoint::Document {
        return Draft {
            kind: Some(JSON),
            body: DOCUMENT.trim_end().as_bytes().to_vec(),
            ..Draft::empty(200)
        };
    }
    let policy =
        "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; frame-ancestors 'none'";
    Draft {
        status: 200,
        kind: Some("text/html; charset=utf-8"),
        body: PAGE.trim_end().as_bytes().to_vec(),
        headers: vec![("Content-Security-Policy", policy.to_owned())],
    }
}

/// An answer with what every one of them says, `reader` being the page that may read it.
fn seal(
    status: u16,
    mut headers: Vec<(&'static str, String)>,
    reader: Option<&str>,
    body: Vec<u8>,
) -> WebReply {
    if reader != Some("*") {
        headers.push(("Vary", "Origin".to_owned()));
    }
    headers.extend([
        ("Cache-Control", "no-store".to_owned()),
        ("X-Content-Type-Options", "nosniff".to_owned()),
        ("Referrer-Policy", "no-referrer".to_owned()),
    ]);
    WebReply {
        status,
        headers,
        body,
    }
}

/// What stands after a `?`, as names and what they are.
fn queries(query: &str) -> Option<Vec<(String, String)>> {
    let pairs = query.split(['&', ';']).filter(|pair| !pair.is_empty());
    let pairs = pairs.take(MOST_QUERIES).map(|pair| {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        Some((decoded(name, true)?, decoded(value, true)?))
    });
    pairs.collect()
}

/// A text without what stands for other signs in an address, if it makes any sense.
fn decoded(text: &str, has_blanks: bool) -> Option<String> {
    let digit = |sign: u8| char::from(sign).to_digit(16);
    let mut signs = text.bytes();
    let mut plain = Vec::with_capacity(text.len());
    while let Some(sign) = signs.next() {
        plain.push(match sign {
            b'%' => {
                let (high, low) = (digit(signs.next()?)?, digit(signs.next()?)?);
                u8::try_from(high * 16 + low).ok()?
            }
            b'+' if has_blanks => b' ',
            sign => sign,
        });
    }
    Some(String::from_utf8_lossy(&plain).into_owned())
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "the tests are to fail then")]
mod tests {
    use super::route::ROUTES;
    use super::{DOCUMENT, PAGE, decoded, queries};

    #[test]
    fn an_address_says_other_signs_by_their_numbers() {
        assert_eq!(decoded("a%20b+c", false).as_deref(), Some("a b+c"));
        assert_eq!(decoded("a%C3%A8+c", true).as_deref(), Some("aè c"));
        for broken in ["%", "%2", "%zz", "%+1"] {
            assert_eq!(decoded(broken, false), None);
        }
        let pairs = queries("page=1&&size;x=%26").unwrap();
        let pairs: Vec<_> = pairs
            .iter()
            .map(|(name, value)| (&**name, &**value))
            .collect();
        assert_eq!(pairs, [("page", "1"), ("size", ""), ("x", "&")]);
    }

    #[test]
    fn everything_that_can_be_asked_is_written_down() {
        let document: serde_json::Value = serde_json::from_str(DOCUMENT).unwrap();
        for route in ROUTES
            .iter()
            .filter(|route| route.path.starts_with("/rooms"))
        {
            let method = route.method.to_lowercase();
            let written = ["paths", route.path, &method]
                .iter()
                .try_fold(&document, |all, name| all.get(name));
            assert!(written.is_some(), "{method} {}", route.path);
            assert!(PAGE.contains(route.path), "{}", route.path);
        }
        assert!(!PAGE.contains("<script"));
    }
}
