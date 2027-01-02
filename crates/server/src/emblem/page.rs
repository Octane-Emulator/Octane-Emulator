//! Where the client sees to them: `/api/badges/custom`.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{fmt, fs, io};

use base64::Engine;
use octane_net::{WebReply, WebRequest};
use serde::Serialize;

use super::drawing::{self, Fault, LARGEST, SIDE};
use super::records::Drawn;
use super::{Emblem, MOST, Terms, code, description, is_drawn, name};
use crate::hotel::Message;
use crate::json::Json;
use crate::pages::{Page, reply, wrong};
use crate::purse::{Booking, Currency};
use crate::reception::guard::Guard;
use crate::reception::{Enquiry, unix_now};
use crate::store::{Store, StoreError};
use crate::whisper::READS;

const PATH: &str = "/api/badges/custom";
/// The most that may be sent.
const LONGEST: usize = 128 * 1024;
/// How often somebody may do something in a minute.
const TURNS: usize = 5;
const MINUTE: Duration = Duration::from_secs(60);
/// How many people are counted before those who have not done anything for a while are forgotten.
const MOST_COUNTED: usize = 10_000;
/// How long the hotel may take to say something.
const PATIENCE: Duration = Duration::from_secs(5);

/// What is known of all of them, once it has been asked.
#[derive(Debug, Default)]
struct Known {
    terms: Option<Arc<Terms>>,
    /// The name and the description of each, by its code.
    texts: Option<BTreeMap<String, (String, String)>>,
    /// How often those have changed.
    version: u64,
}

/// Sees to the badges people draw.
pub struct Emblems {
    store: Arc<dyn Store>,
    hotel: Sender<Message>,
    guard: Guard,
    known: Mutex<Known>,
    turns: Mutex<HashMap<i32, Vec<Instant>>>,
    /// Held while something is made, drawn anew or thrown away, so that nobody has more than they may and two at once do
    /// not lose a badge.
    making: Mutex<()>,
}

impl fmt::Debug for Emblems {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Emblems")
    }
}

/// Why something does not happen: how it goes in HTTP, what the client knows it by, and what it says.
struct Refusal {
    status: u16,
    code: Option<&'static str>,
    error: String,
}

impl Refusal {
    fn plain(status: u16, error: &str) -> Self {
        Self {
            status,
            code: None,
            error: error.to_owned(),
        }
    }

    fn known(status: u16, code: &'static str, error: impl Into<String>) -> Self {
        Self {
            status,
            code: Some(code),
            error: error.into(),
        }
    }
}

impl From<Fault> for Refusal {
    fn from(fault: Fault) -> Self {
        let (code, error) = fault.words();
        Self::known(400, code, error)
    }
}

#[derive(Serialize)]
struct Refused<'a> {
    error: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    code: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Shown<'a> {
    badge_id: &'a str,
    badge_code: &'a str,
    name: &'a str,
    description: &'a str,
    date_created: i32,
    date_edit: i32,
    url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed<'a> {
    badges: Vec<Shown<'a>>,
    max: usize,
    badge_width: u32,
    badge_height: u32,
    max_badge_size_bytes: usize,
    price_badge: i32,
    currency_type: i32,
}

#[derive(Serialize)]
struct Dictionary<'a> {
    texts: BTreeMap<String, &'a str>,
    count: usize,
    version: u64,
}

#[derive(Serialize)]
struct Deleted<'a> {
    deleted: &'a str,
}

fn shown<'a>(emblem: &'a Emblem, terms: &Terms) -> Shown<'a> {
    Shown {
        badge_id: &emblem.code,
        badge_code: &emblem.code,
        name: &emblem.name,
        description: &emblem.text,
        date_created: emblem.made,
        date_edit: emblem.changed,
        url: terms.address_of(&emblem.code),
    }
}

/// What somebody has sent: a picture, a name and a description.
struct Sent {
    picture: Vec<u8>,
    name: String,
    text: String,
}

/// The bytes of a picture that is written in a text, with what it is before it or without.
#[must_use]
pub fn picture(written: &str) -> Option<Vec<u8>> {
    if written.is_empty() {
        return None;
    }
    let written = match written.split_once(',') {
        Some((kind, rest)) if kind.starts_with("data:") => rest,
        _ => written,
    };
    let is_gap = |sign: char| matches!(sign, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r');
    READS.decode(written.replace(is_gap, "")).ok()
}

impl Sent {
    fn read(body: &[u8]) -> Result<Self, Refusal> {
        let body = String::from_utf8_lossy(body);
        let body = if body.is_empty() {
            Json::Object(Vec::new())
        } else {
            serde_json::from_str(&body).unwrap_or(Json::Null)
        };
        if !matches!(body, Json::Object(_)) {
            return Err(Refusal::plain(400, "Invalid JSON body."));
        }
        let word = |name: &str| body.get(name).and_then(Json::words).unwrap_or_default();
        let picture = picture(&word("image"));
        Ok(Self {
            picture: picture.ok_or_else(|| Refusal::plain(400, "Missing or invalid image."))?,
            name: name(&word("name")),
            text: description(&word("description")),
        })
    }
}

fn broken(error: &StoreError) -> Refusal {
    tracing::error!(%error, "a badge that somebody has drawn cannot be looked up");
    Refusal::plain(500, "Server error.")
}

/// When it is now, as the database has it.
fn now() -> i32 {
    i32::try_from(unix_now()).unwrap_or(i32::MAX)
}

impl Emblems {
    /// Sees to those of the hotel that takes in these messages.
    #[must_use]
    pub fn new(store: Arc<dyn Store>, hotel: Sender<Message>, guard: Guard) -> Self {
        Self {
            store,
            hotel,
            guard,
            known: Mutex::default(),
            turns: Mutex::default(),
            making: Mutex::default(),
        }
    }

    fn known(&self) -> std::sync::MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Where they go. That holds until the hotel opens again.
    fn terms(&self) -> Result<Arc<Terms>, Refusal> {
        let mut known = self.known();
        if let Some(terms) = &known.terms {
            return Ok(Arc::clone(terms));
        }
        let terms = self.store.emblem_terms().map_err(|error| broken(&error))?;
        if terms.is_none() {
            tracing::warn!(
                "users_custom_badge_settings is empty, so badges people draw go where they usually do"
            );
        }
        let terms = Arc::new(terms.unwrap_or_default());
        known.terms = Some(Arc::clone(&terms));
        Ok(terms)
    }

    fn all_texts(&self) -> Result<WebReply, Refusal> {
        let mut known = self.known();
        if known.texts.is_none() {
            let texts = self.store.emblem_texts().map_err(|error| broken(&error))?;
            let texts = texts.into_iter();
            known.texts = Some(
                texts
                    .map(|(code, name, text)| (code, (name, text)))
                    .collect(),
            );
            known.version = known.version.saturating_add(1);
        }
        let version = known.version;
        let all = known.texts.iter().flatten();
        let texts = all.flat_map(|(code, (name, text))| {
            [
                (format!("badge_name_{code}"), name.as_str()),
                (format!("badge_desc_{code}"), text.as_str()),
            ]
        });
        let mut reply = reply(
            200,
            &Dictionary {
                texts: texts.collect(),
                count: known.texts.as_ref().map_or(0, BTreeMap::len),
                version,
            },
        );
        reply
            .headers
            .push(("Cache-Control", "public, max-age=30".to_owned()));
        Ok(reply)
    }

    /// Notes what is said of one now, and that there is no such other one any more.
    fn retell(&self, before: Option<&str>, emblem: Option<&Emblem>) {
        let mut known = self.known();
        // Who has not been asked for them yet has them all when they are.
        let Some(texts) = &mut known.texts else {
            return;
        };
        if let Some(before) = before {
            texts.remove(before);
        }
        if let Some(emblem) = emblem {
            let said = (emblem.name.clone(), emblem.text.clone());
            texts.insert(emblem.code.clone(), said);
        }
        known.version = known.version.saturating_add(1);
    }

    fn may_go_on(&self, user: i32) -> Result<(), Refusal> {
        let now = Instant::now();
        let is_recent = |at: &Instant| now.saturating_duration_since(*at) < MINUTE;
        let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        if turns.len() >= MOST_COUNTED {
            turns.retain(|_, turns| turns.iter().any(is_recent));
        }
        let turns = turns.entry(user).or_default();
        turns.retain(is_recent);
        if turns.len() >= TURNS {
            let error = "Too many badge operations. Try again in a moment.";
            return Err(Refusal::known(429, "rate_limited", error));
        }
        turns.push(now);
        Ok(())
    }

    /// A code that no other one has.
    fn new_code(&self) -> Result<String, Refusal> {
        for at in (unix_now()..).take(8) {
            let mut random = [0; 5];
            getrandom::fill(&mut random).map_err(|_| Refusal::plain(500, "Server error."))?;
            let code = code(random, at);
            let other = self.store.emblem(&code).map_err(|error| broken(&error))?;
            if other.is_none() {
                return Ok(code);
            }
        }
        Err(Refusal::plain(500, "Server error."))
    }

    /// Whether somebody is in the hotel, and may spend something.
    fn may_spend(&self, user: i32) -> Option<bool> {
        let (sender, answer) = sync_channel(1);
        let asked = Message::Asked(Enquiry::MaySpend(user, sender));
        self.hotel.send(asked).ok()?;
        answer.recv_timeout(PATIENCE).ok()?
    }

    /// What somebody has to pay for one, if anything.
    fn price(&self, user: i32, terms: &Terms) -> Result<Option<Booking>, Refusal> {
        let price = terms.price;
        if price <= 0 {
            return Ok(None);
        }
        let Some(may) = self.may_spend(user) else {
            let error = "You must be online in the hotel to create a paid badge.";
            return Err(Refusal::known(409, "must_be_online", error));
        };
        let currency = Currency::new(terms.currency);
        if !may {
            return Err(too_poor(terms));
        }
        let reason = if currency == Currency::CREDITS {
            "economy.api.credits"
        } else {
            "economy.api.currency"
        };
        let price = price.saturating_neg();
        Ok(Some(Booking::grant(user, currency, price, reason)))
    }

    fn create(&self, user: i32, sent: Sent) -> Result<WebReply, Refusal> {
        self.may_go_on(user)?;
        let terms = self.terms()?;
        let making = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        let own = self.store.emblems(user).map_err(|error| broken(&error))?;
        if own.len() >= MOST {
            let error = format!("Maximum of {MOST} custom badges reached.");
            return Err(Refusal::known(400, "limit_reached", error));
        }
        let picture = drawing::read(&sent.picture)?;
        let price = self.price(user, &terms)?;
        let now = now();
        let emblem = Emblem {
            id: 0,
            user,
            code: self.new_code()?,
            name: sent.name,
            text: sent.text,
            made: now,
            changed: now,
        };
        put_down(&terms, &emblem.code, &picture)?;
        let paid = match self.store.draw_emblem(&emblem, price.as_ref()) {
            Ok(Drawn::Done(paid)) => paid,
            Ok(Drawn::TooPoor) => {
                throw_away(&terms, &emblem.code);
                return Err(too_poor(&terms));
            }
            Err(error) => {
                throw_away(&terms, &emblem.code);
                tracing::error!(user, %error, "a badge that somebody has drawn is not kept");
                let error = "Could not save the badge.";
                return Err(Refusal::known(500, "db_error", error));
            }
        };
        drop(making);
        self.retell(None, Some(&emblem));
        self.pass_on(user, price.zip(paid));
        tracing::info!(user, code = emblem.code, "somebody has drawn a badge");
        Ok(reply(201, &shown(&emblem, &terms)))
    }

    /// The hotel hears that somebody has other badges, and perhaps less money.
    fn pass_on(&self, user: i32, paid: Option<(Booking, crate::purse::Booked)>) {
        let news = Message::Asked(Enquiry::Decorated(user, paid.map(Box::new)));
        if self.hotel.send(news).is_err() {
            tracing::warn!(
                user,
                "the hotel does not hear that somebody has other badges"
            );
        }
    }

    /// One of somebody's own.
    fn own(&self, user: i32, code: &str) -> Result<Emblem, Refusal> {
        let emblem = self.store.emblem(code).map_err(|error| broken(&error))?;
        let own = emblem.filter(|emblem| emblem.user == user);
        own.ok_or_else(|| Refusal::known(404, "not_found", "Badge not found."))
    }

    fn update(&self, user: i32, before: &str, sent: Sent) -> Result<WebReply, Refusal> {
        self.may_go_on(user)?;
        let terms = self.terms()?;
        let making = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        let own = self.own(user, before)?;
        let picture = drawing::read(&sent.picture)?;
        let emblem = Emblem {
            code: self.new_code()?,
            name: sent.name,
            text: sent.text,
            changed: now(),
            ..own
        };
        put_down(&terms, &emblem.code, &picture)?;
        if let Err(error) = self.store.redraw_emblem(&emblem, before) {
            throw_away(&terms, &emblem.code);
            tracing::error!(user, %error, "a badge that somebody has drawn anew is not kept");
            let error = "Could not update the badge.";
            return Err(Refusal::known(500, "db_error", error));
        }
        drop(making);
        self.retell(Some(before), Some(&emblem));
        self.pass_on(user, None);
        throw_away(&terms, before);
        Ok(reply(200, &shown(&emblem, &terms)))
    }

    fn delete(&self, user: i32, code: &str) -> Result<WebReply, Refusal> {
        self.may_go_on(user)?;
        let terms = self.terms()?;
        let making = self.making.lock().unwrap_or_else(PoisonError::into_inner);
        let own = self.own(user, code)?;
        if let Err(error) = self.store.drop_emblem(&own) {
            tracing::error!(user, %error, "a badge that somebody has drawn is not done away with");
            let error = "Could not delete the badge.";
            return Err(Refusal::known(500, "db_error", error));
        }
        drop(making);
        self.retell(Some(code), None);
        self.pass_on(user, None);
        throw_away(&terms, code);
        Ok(reply(200, &Deleted { deleted: code }))
    }

    fn list(&self, user: i32) -> Result<WebReply, Refusal> {
        let terms = self.terms()?;
        let own = self.store.emblems(user).map_err(|error| broken(&error))?;
        Ok(reply(
            200,
            &Listed {
                badges: own.iter().map(|emblem| shown(emblem, &terms)).collect(),
                max: MOST,
                badge_width: SIDE,
                badge_height: SIDE,
                max_badge_size_bytes: LARGEST,
                price_badge: terms.price,
                currency_type: terms.currency,
            },
        ))
    }

    fn serve(&self, request: &WebRequest, rest: &str) -> Result<WebReply, Refusal> {
        let is_look = matches!(request.method.as_str(), "GET" | "HEAD");
        if rest == "/texts" {
            if !is_look {
                return Err(Refusal::plain(405, "Use GET."));
            }
            return match self.guard.lets_look(request) {
                Ok(()) => self.all_texts(),
                Err(seconds) => {
                    let error = format!("Too many requests. Try again in {seconds}s.");
                    Err(Refusal::plain(429, &error))
                }
            };
        }
        let Some(user) = self.guard.asker(request) else {
            return Err(Refusal::plain(401, "Authentication required."));
        };
        if request.body.len() > LONGEST {
            return Err(Refusal::plain(413, "Payload too large."));
        }
        let code = rest.strip_prefix('/').unwrap_or_default();
        match request.method.as_str() {
            _ if code.is_empty() => match request.method.as_str() {
                "POST" => self.create(user, Sent::read(&request.body)?),
                _ if is_look => self.list(user),
                _ => Err(Refusal::plain(405, "Use GET or POST.")),
            },
            _ if !is_drawn(code) => Err(Refusal::plain(400, "Invalid badge id.")),
            "PUT" | "POST" => self.update(user, code, Sent::read(&request.body)?),
            "DELETE" => self.delete(user, code),
            _ => Err(Refusal::plain(405, "Use PUT or DELETE.")),
        }
    }
}

fn too_poor(terms: &Terms) -> Refusal {
    let what = if terms.currency == Currency::CREDITS.get() {
        "credits"
    } else {
        "of that currency"
    };
    let error = format!("You don't have enough {what} (need {}).", terms.price);
    Refusal::known(402, "insufficient_funds", error)
}

/// Where the file of one is, if there is anywhere for them.
fn file(terms: &Terms, code: &str) -> Option<PathBuf> {
    let is_one = is_drawn(code) && !terms.folder.is_empty();
    is_one.then(|| Path::new(&terms.folder).join(format!("{code}.gif")))
}

fn put_down(terms: &Terms, code: &str, picture: &octane_photo::Picture) -> Result<(), Refusal> {
    let Some(file) = file(terms, code) else {
        let error = "Custom badge storage path is not configured.";
        return Err(Refusal::known(400, "not_configured", error));
    };
    let written = drawing::gif(picture)
        .map_err(io::Error::other)
        .and_then(|gif| {
            fs::create_dir_all(&terms.folder)?;
            fs::write(&file, gif)
        });
    written.map_err(|error| {
        tracing::error!(?file, %error, "a badge that somebody has drawn cannot be put down");
        Refusal::known(500, "write_failed", "Could not save the badge file.")
    })
}

fn throw_away(terms: &Terms, code: &str) {
    let Some(file) = file(terms, code) else {
        return;
    };
    if let Err(error) = fs::remove_file(&file)
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(?file, %error, "the file of a badge that is no more stays");
    }
}

impl Page for Emblems {
    fn answer(&self, request: &WebRequest) -> Option<WebReply> {
        let rest = request.path.strip_prefix(PATH)?;
        if !rest.is_empty() && !rest.starts_with('/') {
            return None;
        }
        let answer = self.serve(request, rest);
        Some(answer.unwrap_or_else(|refusal| match refusal.code {
            None => wrong(refusal.status, &refusal.error),
            code => reply(
                refusal.status,
                &Refused {
                    error: &refusal.error,
                    code,
                },
            ),
        }))
    }
}
