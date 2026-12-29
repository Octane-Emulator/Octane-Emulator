//! Requests of web pages that are encrypted one by one.
//!
//! A hotel need not have TLS, and what goes through a proxy is read there. So the client can encrypt what it asks by
//! itself: it asks for the hotel's public key once, sends its own along with each request, and gets the answer
//! encrypted as well. The files it begins with can be had the same way. What is asked goes on to whoever answers
//! ordinary requests, who does not know the difference.

mod files;
mod key;

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::alphabet::STANDARD;
use base64::engine::general_purpose::GeneralPurpose;
use base64::engine::{DecodePaddingMode, GeneralPurposeConfig};
use polaris_net::{Answers, WebReply, WebRequest};

pub use files::Files;
use key::hex;
pub use key::{OwnKey, PageKey, SharedKey};

use crate::house::Settings;
use crate::json::Json;
use crate::reception::care::Secret;
use crate::reception::limiter::bucket;

/// Reads what Java reads: the end may be filled up or not.
const READS: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

/// How far off the clock of a page may be, in milliseconds.
const MOST_OFF: u64 = 90_000;
/// For how long a request is not to be heard again.
const REMEMBERED: i64 = 120_000;
/// The most requests to remember, and places to count them for. Strangers decide how many there are.
const MOST_COUNTED: usize = 100_000;
/// The most a page may send with its key.
const LONGEST_KEY: usize = 4096;

/// How much of this is there, and for whom.
#[derive(Debug, Clone)]
pub struct WhisperCare {
    /// Whether requests may be encrypted.
    pub is_on: bool,
    /// Whether those of the client have to be.
    pub is_needed: bool,
    /// The longest one, as it is sent.
    pub longest: usize,
    /// How many each address may send in a minute. There is no limit without one.
    pub most: Option<u32>,
    /// What the hotel's key is made of. It is another one each time without.
    pub secret: Secret,
    /// For how many seconds a page keeps its key.
    pub lasts: i32,
    /// The files that are to be had encrypted.
    pub files: Files,
}

impl WhisperCare {
    /// Reads it from the settings.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let longest: i32 = settings.number("nitro.secure.api.max_payload_bytes", 65_536);
        let longest = usize::try_from(longest).ok().filter(|&longest| longest > 0);
        let most: i32 = settings.number("nitro.secure.api.requests_per_minute", 600);
        let lasts: i32 = settings.number("nitro.secure.session_ttl_sec", 300);
        Self {
            is_on: settings.flag("nitro.secure.api.enabled", true),
            is_needed: settings.flag("nitro.secure.api.required", false),
            longest: longest.unwrap_or(65_536),
            most: u32::try_from(most).ok().filter(|&most| most > 0),
            secret: Secret(settings.text("nitro.secure.master_key", "")),
            lasts: if lasts > 0 { lasts } else { 300 },
            files: Files::new(settings),
        }
    }
}

/// Reads requests that are encrypted, and has them answered.
#[derive(Debug)]
pub struct Whisper {
    inner: Arc<dyn Answers>,
    care: WhisperCare,
    key: OwnKey,
    heard: Mutex<Heard>,
    counts: Mutex<HashMap<(bool, String), (Instant, u32)>>,
}

/// Why a request is not listened to.
struct Refusal(u16, String);

impl Refusal {
    fn of(status: u16, why: &str) -> Self {
        Self(status, why.to_owned())
    }

    /// It cannot be read at all.
    fn unread() -> Self {
        Self::of(400, "Invalid secure payload.")
    }

    fn told(&self) -> WebReply {
        plain(self.0, &self.1)
    }
}

impl Whisper {
    /// Puts this in front of whoever answers. `None` if there is nothing random to make a key of.
    #[must_use]
    pub fn new(inner: Arc<dyn Answers>, care: WhisperCare) -> Option<Self> {
        Some(Self {
            inner,
            key: OwnKey::of(&care.secret.0)?,
            care,
            heard: Mutex::default(),
            counts: Mutex::default(),
        })
    }

    /// The same with other settings, which knows what it has heard.
    #[must_use]
    pub fn with(mut self, care: WhisperCare) -> Self {
        self.care = care;
        self
    }

    /// Answers a request that came in at this time, in milliseconds since 1970.
    #[must_use]
    pub fn hear(&self, request: &WebRequest, now: i64) -> WebReply {
        let path = request.path.as_str();
        if self.care.files.are_there && matches!(path, "/nitro-sec/bootstrap" | "/nitro-sec/file") {
            return self.hand_out(request);
        }
        if !self.care.is_on || !path.starts_with("/api/") || path.starts_with("/api/public/") {
            return self.inner.answer(request);
        }
        if request.header("x-nitro-api") != "1" {
            if self.care.is_needed && is_of_client(path) {
                return plain(403, "Secure API required.");
            }
            return self.inner.answer(request);
        }
        let (key, request) = match self.understand(request, now) {
            Ok(understood) => understood,
            Err(refusal) => return refusal.told(),
        };
        let reply = self.inner.answer(&request);
        match key.close(&reply.body) {
            Some(body) => self.sealed(reply, &body, &key),
            // It asked for an answer nobody else can read, so it is not told one that anybody can.
            None => plain(500, "Secure response failed."),
        }
    }

    fn understand(
        &self,
        request: &WebRequest,
        now: i64,
    ) -> Result<(SharedKey, WebRequest), Refusal> {
        if !self.may_ask(false, request, self.care.most) {
            return Err(Refusal::of(429, "Too many requests."));
        }
        let page = request.header("x-nitro-key");
        if page.trim().is_empty() {
            return Err(Refusal::of(401, "Missing key."));
        }
        let page = PageKey::read(page).ok_or_else(|| Refusal::of(400, "Invalid key."))?;
        let key = self.key.with_page(&page).ok_or_else(Refusal::unread)?;
        if request.body.is_empty() {
            return Ok((key, request.clone()));
        }
        if request.body.len() > self.care.longest {
            return Err(Refusal::of(413, "Secure payload too large."));
        }
        let sealed = unhex(&String::from_utf8_lossy(&request.body))
            .ok_or_else(|| Refusal::of(400, "Invalid encrypted hex payload."))?;
        if sealed.len() < 13 {
            return Err(Refusal::of(400, "Encrypted payload is too short."));
        }
        let mut said = key.open(&sealed).ok_or_else(Refusal::unread)?;
        if matches!(request.method.as_str(), "POST" | "PUT" | "PATCH" | "DELETE") {
            said = self.unwrap(&said, request, &key, now)?;
        }
        Ok((key, request.with_body(said)))
    }

    /// What changes something says what it is for and when, so that nobody can send it again, or somewhere else.
    fn unwrap(
        &self,
        said: &[u8],
        request: &WebRequest,
        key: &SharedKey,
        now: i64,
    ) -> Result<Vec<u8>, Refusal> {
        let said = String::from_utf8_lossy(said);
        let said: Json = serde_json::from_str(&said).map_err(|_| Refusal::unread())?;
        if !matches!(said, Json::Object(_)) {
            return Err(Refusal::unread());
        }
        let word = |name: &str| match said.get(name) {
            None => Ok(String::new()),
            Some(value) => value.words().ok_or_else(Refusal::unread),
        };
        let at = match said.get("ts") {
            None => 0,
            Some(value) => moment(&value.words().ok_or_else(Refusal::unread)?)?,
        };
        let (nonce, method, path, body) = (
            word("nonce")?,
            word("method")?,
            word("path")?,
            word("body")?,
        );
        let refused = |why: &str| Err(Refusal::of(400, why));
        if now.wrapping_sub(at).unsigned_abs() > MOST_OFF {
            return refused("Secure request expired.");
        }
        if !request.method.eq_ignore_ascii_case(&method) {
            return refused("Secure request method mismatch.");
        }
        if request.target != path {
            return refused("Secure request path mismatch.");
        }
        if nonce.trim().is_empty() {
            return refused("Missing secure request nonce.");
        }
        let is_sign = |byte: u8| byte.is_ascii_alphanumeric() || b"+/=_.:-".contains(&byte);
        if !(16..=128).contains(&nonce.len()) || !nonce.bytes().all(is_sign) {
            return refused("Secure request nonce malformed.");
        }
        let mut heard = self.heard.lock().unwrap_or_else(PoisonError::into_inner);
        if !heard.is_new(format!("{}:{nonce}", key.mark()), now) {
            return refused("Secure request replay detected.");
        }
        drop(heard);
        READS
            .decode(body)
            .map_err(|_| Refusal::of(400, "Illegal base64 character"))
    }

    /// An answer as only the page can read it.
    fn sealed(&self, reply: WebReply, body: &[u8], key: &SharedKey) -> WebReply {
        let mut headers = reply.headers;
        headers.retain(|(name, _)| !name.eq_ignore_ascii_case("content-type"));
        headers.push(("Content-Type", "text/plain; charset=utf-8".to_owned()));
        headers.push(("X-Nitro-Sec", "1".to_owned()));
        headers.push(("X-Nitro-Key-Fp", self.key.mark().to_owned()));
        headers.push(("X-Nitro-Derive-Fp", key.mark().to_owned()));
        WebReply {
            status: reply.status,
            headers,
            body: hex(body).into_bytes(),
        }
    }

    /// Gives a page the hotel's key, or a file.
    fn hand_out(&self, request: &WebRequest) -> WebReply {
        let mut mark = None;
        let told = if !self.may_ask(true, request, Some(self.care.files.most)) {
            Err(Refusal::of(429, "Too many requests."))
        } else if request.path == "/nitro-sec/bootstrap" {
            self.introduce(request)
        } else {
            self.fetch(request).map(|(file, key)| {
                mark = Some(key);
                plain(200, &file)
            })
        };
        let mut reply = told.unwrap_or_else(|refusal| refusal.told());
        let headers = &mut reply.headers;
        let stale = "no-store, no-cache, must-revalidate";
        headers.push(("Cache-Control", stale.to_owned()));
        headers.push(("X-Nitro-Key-Fp", self.key.mark().to_owned()));
        if let Some(mark) = mark {
            headers.push(("X-Nitro-Sec", "1".to_owned()));
            headers.push(("X-Nitro-Derive-Fp", mark));
        }
        reply
    }

    fn introduce(&self, request: &WebRequest) -> Result<WebReply, Refusal> {
        if request.method != "POST" {
            return Err(Refusal::of(405, "Use POST."));
        }
        if request.body.len() > LONGEST_KEY {
            return Err(Refusal::of(413, "Payload too large."));
        }
        let unread = || Refusal::of(400, "Invalid bootstrap.");
        let said = String::from_utf8_lossy(&request.body);
        let said: Json = serde_json::from_str(&said).map_err(|_| unread())?;
        let page = match &said {
            Json::Object(_) => match said.get("key") {
                None => String::new(),
                Some(value) => value.words().ok_or_else(unread)?,
            },
            _ => return Err(unread()),
        };
        if page.is_empty() {
            return Err(Refusal::of(400, "Missing key."));
        }
        PageKey::read(&page).ok_or_else(|| Refusal::of(400, "Invalid key."))?;
        let told = Json::Object(vec![
            ("key".to_owned(), Json::Text(self.key.public())),
            ("ttl".to_owned(), Json::Number(self.care.lasts.into())),
        ]);
        Ok(WebReply {
            status: 200,
            headers: vec![("Content-Type", "application/json; charset=utf-8".to_owned())],
            body: told.to_string().into_bytes(),
        })
    }

    /// A file, encrypted, and what the key it is encrypted with can be told by.
    fn fetch(&self, request: &WebRequest) -> Result<(String, String), Refusal> {
        if !matches!(request.method.as_str(), "GET" | "HEAD") {
            return Err(Refusal::of(405, "Use GET."));
        }
        let asked = files::Asked::read(&request.target).ok_or_else(|| Refusal::of(400, ""))?;
        let page = match request.header("x-nitro-key") {
            "" => asked.first("key"),
            page => page,
        };
        if page.is_empty() {
            return Err(Refusal::of(401, "Missing key."));
        }
        let page = PageKey::read(page).ok_or_else(|| Refusal::of(400, "Invalid key."))?;
        let folder = match asked.first("kind") {
            "config" => &self.care.files.config,
            "gamedata" => &self.care.files.gamedata,
            _ => return Err(Refusal::of(400, "Invalid kind.")),
        };
        let broken = || Refusal::of(500, "Server error.");
        let key = self.key.with_page(&page).ok_or_else(broken)?;
        let file = self.care.files.read(folder, asked.first("file"));
        let file = file.map_err(|trouble| match trouble {
            files::Trouble::Refused(why) => Refusal(400, why),
            files::Trouble::Missing => Refusal::of(404, "Not found."),
        })?;
        let sealed = key.close(&file).ok_or_else(broken)?;
        Ok((hex(&sealed), key.mark().to_owned()))
    }

    /// Whether whoever asks has not asked too often in the last minute. Files are counted by themselves.
    fn may_ask(&self, is_file: bool, request: &WebRequest, most: Option<u32>) -> bool {
        let Some(most) = most else {
            return true;
        };
        let now = Instant::now();
        let is_over = |since: &Instant| now.duration_since(*since).as_secs() >= 60;
        let mut counts = self.counts.lock().unwrap_or_else(PoisonError::into_inner);
        if counts.len() >= MOST_COUNTED {
            counts.retain(|_, (since, _)| !is_over(since));
            if counts.len() >= MOST_COUNTED {
                counts.clear();
            }
        }
        let key = (is_file, bucket(&request.address.to_string()));
        let (since, times) = counts.entry(key).or_insert((now, 0));
        if is_over(since) {
            (*since, *times) = (now, 0);
        }
        *times = times.saturating_add(1);
        *times <= most
    }
}

impl Answers for Whisper {
    fn answer(&self, request: &WebRequest) -> WebReply {
        let since = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = since.map_or(0, |since| since.as_millis());
        self.hear(request, i64::try_from(now).unwrap_or(i64::MAX))
    }

    fn busy(&self) -> WebReply {
        self.inner.busy()
    }
}

/// What has been heard a short while ago, and when.
#[derive(Debug, Default)]
struct Heard {
    known: HashSet<Arc<str>>,
    in_turn: VecDeque<(i64, Arc<str>)>,
}

impl Heard {
    fn is_new(&mut self, what: String, now: i64) -> bool {
        while let Some((at, first)) = self.in_turn.front()
            && (now.saturating_sub(*at) >= REMEMBERED || self.in_turn.len() >= MOST_COUNTED)
        {
            self.known.remove(first);
            self.in_turn.pop_front();
        }
        let what: Arc<str> = what.into();
        let is_new = self.known.insert(Arc::clone(&what));
        if is_new {
            self.in_turn.push_back((now, what));
        }
        is_new
    }
}

/// What only the client asks, so that it is odd when it is not encrypted.
fn is_of_client(path: &str) -> bool {
    ["/api/auth", "/api/badges"].iter().any(|root| {
        let rest = path.strip_prefix(root);
        rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    })
}

/// A time in milliseconds, as Java makes a whole number of what is written.
fn moment(text: &str) -> Result<i64, Refusal> {
    if let Ok(at) = text.parse() {
        return Ok(at);
    }
    let number = text.parse::<f64>().ok().filter(|number| number.is_finite());
    let whole = number.and_then(|number| format!("{:.0}", number.trunc()).parse().ok());
    whole.ok_or_else(|| Refusal(400, format!("For input string: \"{text}\"")))
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim_matches(|sign: char| sign <= ' ').as_bytes();
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let digit = |byte: &u8| {
        let digit = char::from(*byte).to_digit(16)?;
        u8::try_from(digit).ok()
    };
    let (twos, _) = text.as_chunks::<2>();
    twos.iter()
        .map(|[high, low]| Some(digit(high)? << 4 | digit(low)?))
        .collect()
}

fn plain(status: u16, text: &str) -> WebReply {
    WebReply {
        status,
        headers: vec![("Content-Type", "text/plain; charset=utf-8".to_owned())],
        body: text.as_bytes().to_vec(),
    }
}
