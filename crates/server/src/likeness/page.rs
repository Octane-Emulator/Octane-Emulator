//! Where the client sees to them: `/profile-images/`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{fmt, fs, thread};

use polaris_net::{WebReply, WebRequest};
use polaris_photo::Spot;
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::album::{Fault, moves, moving, still};
use super::records::Likeness;
use super::{AlbumCare, Kind, LARGEST, Mixture};
use crate::hotel::Message;
use crate::pages::{Page, reply};
use crate::profile::{Chooser, Part, ProfileCare};
use crate::reception::Enquiry;
use crate::reception::guard::Guard;
use crate::store::{Store, StoreError};
use crate::whisper::Asked;

const FOLDER: &str = "/profile-images/";
/// How long somebody waits between one change and the next that is no new picture.
const BREATH: Duration = Duration::from_secs(1);
/// How many that move are made at once. One can take 16 megabytes while that is done.
const AT_ONCE: usize = 2;
/// How many people are counted before those who have not done anything for a while are forgotten.
const MOST_COUNTED: usize = 10_000;
/// How long the hotel may take to say something.
const PATIENCE: Duration = Duration::from_secs(5);

/// Why something does not happen: how it goes in HTTP, and what the client knows it by.
type Refusal = (u16, &'static str);

const INVALID: Refusal = (400, "invalid");
const UNKNOWN: Refusal = (401, "unauthorized");
const DISABLED: Refusal = (403, "disabled");
const BLOCKED: Refusal = (403, "blocked");
const LOCKED: Refusal = (403, "locked");
const NOT_FOUND: Refusal = (404, "not_found");
const WRONG_WAY: Refusal = (405, "invalid");
const TOO_LARGE: Refusal = (413, "too_large");
const TOO_SOON: Refusal = (429, "rate_limited");
const FAILED: Refusal = (500, "failed");

impl From<Fault> for Refusal {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Invalid => INVALID,
            Fault::TooLarge => TOO_LARGE,
            Fault::Failed => FAILED,
        }
    }
}

fn broken(error: &StoreError) -> Refusal {
    tracing::error!(%error, "the pictures on a profile cannot be looked up");
    FAILED
}

/// When people last did something.
#[derive(Debug, Default)]
struct Turns(Mutex<HashMap<i32, Instant>>);

impl Turns {
    /// Whether somebody may do something again. If not, `counts` says whether it begins anew all the same.
    fn take(&self, user: i32, pause: Duration, counts: bool) -> bool {
        let now = Instant::now();
        let is_over = |at: Instant| now.saturating_duration_since(at) >= pause;
        let mut turns = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if turns.len() >= MOST_COUNTED {
            turns.retain(|_, at| !is_over(*at));
        }
        let may = turns.get(&user).is_none_or(|&at| is_over(at));
        if may || counts {
            turns.insert(user, now);
        }
        may
    }
}

/// Holds a place among those that are made at once.
struct Place<'a>(&'a AtomicUsize);

impl<'a> Place<'a> {
    fn take(taken: &'a AtomicUsize) -> Option<Self> {
        let place = Self(taken);
        (taken.fetch_add(1, Ordering::AcqRel) < AT_ONCE).then_some(place)
    }
}

impl Drop for Place<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Sees to the pictures on profiles.
pub struct Likenesses {
    store: Arc<dyn Store>,
    hotel: Sender<Message>,
    guard: Guard,
    album: AlbumCare,
    care: ProfileCare,
    /// Who put up a picture when.
    hung: Turns,
    /// Who changed something else when.
    changed: Turns,
    making: AtomicUsize,
}

impl fmt::Debug for Likenesses {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Likenesses")
    }
}

#[derive(Serialize)]
struct Outcome<'a> {
    ok: bool,
    code: &'a str,
}

/// Something in JSON that nobody keeps.
fn told(status: u16, what: &impl Serialize) -> WebReply {
    let mut reply = reply(status, what);
    reply.headers.push(("Cache-Control", "no-store".to_owned()));
    reply
}

fn done() -> WebReply {
    told(
        200,
        &Outcome {
            ok: true,
            code: "ok",
        },
    )
}

fn plain(status: u16) -> WebReply {
    WebReply {
        status,
        headers: Vec::new(),
        body: Vec::new(),
    }
}

/// Where somebody has put a picture that moves, if they say so.
fn spot(asked: &Asked) -> Option<Spot> {
    let number = |name| {
        let number: f64 = asked.first(name).trim().parse().ok()?;
        number.is_finite().then_some(number)
    };
    Some(Spot {
        scale: number("scale").filter(|scale| *scale > 0.0)?,
        x: number("cx")?,
        y: number("cy")?,
        is_sharp: asked.first("pixelated") == "1",
    })
}

impl Likenesses {
    /// Sees to those of the hotel that takes in these messages.
    #[must_use]
    pub fn new(
        store: Arc<dyn Store>,
        hotel: Sender<Message>,
        guard: Guard,
        (album, care): (AlbumCare, ProfileCare),
    ) -> Self {
        Self {
            store,
            hotel,
            guard,
            album,
            care,
            hung: Turns::default(),
            changed: Turns::default(),
            making: AtomicUsize::new(0),
        }
    }

    /// Has files go that nobody has any more. Nothing waits for that.
    pub fn tidy(&self) {
        let (store, album) = (Arc::clone(&self.store), self.album.clone());
        let work = move || {
            if let Err(error) = album.tidy(&*store) {
                tracing::warn!(%error, "nobody can say which pictures are nobody's, so all of them stay");
            }
        };
        if let Err(error) = thread::Builder::new()
            .name("pictures".to_owned())
            .spawn(work)
        {
            tracing::warn!(%error, "pictures that nobody has any more stay");
        }
    }

    /// Whoever asks, as far as it matters for what they may pick. That is nobody when they are not in the hotel.
    fn chooser(&self, user: i32) -> Option<Chooser> {
        let (sender, answer) = sync_channel(1);
        let asked = Message::Asked(Enquiry::Chooses(user, sender));
        self.hotel.send(asked).ok()?;
        answer.recv_timeout(PATIENCE).ok()?
    }

    /// Whether somebody may have a picture of their own.
    fn may_show(&self, user: i32) -> Result<(), Refusal> {
        if !self.care.has_pictures {
            return Err(DISABLED);
        }
        let shown = self.store.shown_likeness(user);
        if shown.map_err(|error| broken(&error))?.is_barred {
            return Err(BLOCKED);
        }
        Ok(())
    }

    fn put_up(
        &self,
        (user, kind): (i32, Kind),
        picture: &[u8],
        asked: &Asked,
    ) -> Result<WebReply, Refusal> {
        if picture.len() > LARGEST {
            return Err(TOO_LARGE);
        }
        self.may_show(user)?;
        if !self.hung.take(user, self.album.pause, false) {
            return Err(TOO_SOON);
        }
        let (made, ending) = if moves(picture) {
            let spot = spot(asked).filter(|_| kind == Kind::Banner);
            let spot = spot.ok_or(INVALID)?;
            let _place = Place::take(&self.making).ok_or(TOO_SOON)?;
            (moving(picture, spot)?, "gif")
        } else {
            (still(kind, picture)?, "jpg")
        };
        let file = self
            .album
            .put_up(&*self.store, (user, kind), &made, ending)?;
        tracing::info!(user, file, "somebody has put a picture on their profile");
        Ok(told(200, &json!({"ok": true, "code": "ok", "file": file})))
    }

    /// One of somebody's own.
    fn own(&self, user: i32, kind: Kind, asked: &Asked) -> Result<Likeness, Refusal> {
        let id = asked.first("id").parse().unwrap_or(0);
        let own = self.store.likeness(id).map_err(|error| broken(&error))?;
        let own = own.filter(|own| (own.user, own.kind) == (user, kind));
        own.ok_or(NOT_FOUND)
    }

    fn change(&self, user: i32) -> Result<(), Refusal> {
        let may = self.changed.take(user, BREATH, true);
        may.then_some(()).ok_or(TOO_SOON)
    }

    /// What there is to pick, and why somebody may not pick some of it.
    fn options(&self, user: i32) -> Result<WebReply, Refusal> {
        let gallery = self.store.gallery().map_err(|error| broken(&error))?;
        let chooser = self.chooser(user);
        let mut categories = Map::new();
        for part in Part::ALL.into_iter().filter(|_| !gallery.is_empty()) {
            let listed = gallery.of(part).into_iter().map(|number| {
                let why = match chooser {
                    None => "offline",
                    Some(chooser) => gallery.refuses(chooser, part, number).unwrap_or_default(),
                };
                (number.to_string(), Value::from(why))
            });
            categories.insert(part.name().to_owned(), listed.collect());
        }
        Ok(told(
            200,
            &json!({
                "ok": true,
                "code": "ok",
                "enforced": !gallery.is_empty(),
                "categories": categories,
                "features": self.care.parts(),
            }),
        ))
    }

    fn mix(&self, user: i32, asked: &Asked) -> Result<WebReply, Refusal> {
        let mixture = asked.any("value").and_then(Mixture::read).ok_or(INVALID)?;
        if mixture.card != 0 {
            let gallery = self.store.gallery().map_err(|error| broken(&error))?;
            // Whoever is not there gets by when anybody may have anything.
            let chooser = self.chooser(user);
            let may = gallery.is_empty()
                || chooser.is_some_and(|who| gallery.allows(who, Part::Card, mixture.card));
            if !may {
                return Err(LOCKED);
            }
        }
        self.change(user)?;
        let kept = self.store.keep_mixture(user, &mixture.written);
        kept.map_err(|error| broken(&error))?;
        Ok(done())
    }

    fn library(&self, user: i32, kind: Kind) -> Result<WebReply, Refusal> {
        let own = self.store.likenesses(user, kind);
        let own = own.map_err(|error| broken(&error))?.into_iter();
        let items = own.map(|own| json!({"id": own.id, "file": own.file, "createdAt": own.made}));
        let items: Vec<Value> = items.collect();
        Ok(told(
            200,
            &json!({"ok": true, "code": "ok", "items": items}),
        ))
    }

    /// Answers what somebody asks for themselves.
    fn serve(&self, request: &WebRequest, what: &str) -> Result<WebReply, Refusal> {
        let user = self.guard.asker(request).ok_or(UNKNOWN)?;
        let method = request.method.as_str();
        if what == "options" {
            return self.options(user);
        }
        let asked = Asked::read(&request.target).ok_or(FAILED)?;
        if what == "style" {
            if method != "POST" {
                return Err(WRONG_WAY);
            }
            return self.mix(user, &asked);
        }
        if what == "select" && method != "POST" {
            return Err(WRONG_WAY);
        }
        let kind = Kind::named(asked.first("kind")).ok_or(INVALID)?;
        match (what, method) {
            ("upload", "POST") => return self.put_up((user, kind), &request.body, &asked),
            ("upload", "DELETE") => {
                let gone = self.store.show_likeness(user, kind, None);
                gone.map_err(|error| broken(&error))?;
            }
            ("library", "GET") => return self.library(user, kind),
            ("library", "DELETE") => {
                self.change(user)?;
                let own = self.own(user, kind, &asked)?;
                let gone = self.album.remove(&*self.store, &own, user);
                gone.map_err(|error| broken(&error))?;
            }
            ("select", _) => {
                self.change(user)?;
                self.may_show(user)?;
                let own = self.own(user, kind, &asked)?;
                let shown = self.store.show_likeness(user, kind, Some(&own.file));
                shown.map_err(|error| broken(&error))?;
            }
            _ => return Err(WRONG_WAY),
        }
        Ok(done())
    }

    /// A picture, for anybody who wants to see it.
    fn show(&self, request: &WebRequest, name: &str) -> WebReply {
        if !matches!(request.method.as_str(), "GET" | "HEAD") {
            return plain(405);
        }
        let file = self.album.file(name).filter(|file| file.is_file());
        let Some(body) = file.and_then(|file| fs::read(file).ok()) else {
            return plain(404);
        };
        let kind = if name
            .split_once('.')
            .is_some_and(|(_, ending)| ending == "gif")
        {
            "image/gif"
        } else {
            "image/jpeg"
        };
        let headers = [
            ("Content-Type", kind),
            // No other picture ever has the same name.
            ("Cache-Control", "public, max-age=31536000, immutable"),
            ("X-Content-Type-Options", "nosniff"),
            ("Access-Control-Allow-Origin", "*"),
        ];
        WebReply {
            status: 200,
            headers: headers.map(|(name, value)| (name, value.to_owned())).into(),
            body,
        }
    }
}

impl Page for Likenesses {
    fn answer(&self, request: &WebRequest) -> Option<WebReply> {
        let what = request.path.strip_prefix(FOLDER)?;
        if !matches!(what, "upload" | "options" | "library" | "select" | "style") {
            return Some(self.show(request, what));
        }
        let answer = self.serve(request, what);
        Some(answer.unwrap_or_else(|(status, code)| told(status, &Outcome { ok: false, code })))
    }
}
