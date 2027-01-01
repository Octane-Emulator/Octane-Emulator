//! What the hotel's own website has it do, over HTTP.
//!
//! These are the orders of [`rcon`](crate::rcon), on the port the game is on. A website signs each with a secret, so that
//! it need not be on the same machine, and may only ask what its key is for. Who may ask is in a table of its own,
//! `emulator_api`, which can be changed while the hotel is open.

pub mod notary;
pub mod records;
pub mod scope;
mod table;

use std::collections::HashMap;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use octane_net::{Proxies, WebReply, WebRequest};
use serde::Serialize;
use serde_json::{Map, Value};
use tokio::runtime::Handle;

use crate::hotel::Message;
use crate::house::Settings;
use crate::pages::Page;
use crate::rcon::care::{Pace, plain};
use crate::rcon::listen::{Turns, pass_on};
use crate::rcon::{Order, Outcome, RconCare, Reply, as_text};
use crate::store::Store;
use notary::{Key, Notary, Signed, keys};
use scope::may_ask;

const INDEX: &str = "/api/cms";
const PING: &str = "/api/cms/ping";
const COMMANDS: &str = "/api/cms/commands";
const COMMAND: &str = "/api/cms/command";

/// For how long what the table says is not asked again.
const FRESH: Duration = Duration::from_secs(15);
/// The most places to count requests for, and how long after the last one they are forgotten.
const MOST_COUNTED: usize = 1024;
const FORGOTTEN: Duration = Duration::from_secs(600);

/// What the settings say of it.
#[derive(Debug, Clone)]
pub struct WebsiteCare {
    /// Whether it is there.
    pub is_on: bool,
    /// Who may come, by the address of their connection: addresses, and networks such as `10.0.0.0/8`.
    pub allowed: Vec<String>,
    /// What else there is of it, for what the table does not say.
    otherwise: HashMap<String, String>,
}

impl WebsiteCare {
    /// Reads it from the settings.
    #[must_use]
    pub fn new(settings: &Settings) -> Self {
        let allowed = settings.text("cms.api.allowed", "127.0.0.1;::1");
        let others = settings.named("cms.api.");
        Self {
            is_on: settings.flag("cms.api.enabled", false),
            allowed: allowed
                .split(';')
                .map(|entry| entry.trim().to_owned())
                .collect(),
            // The secrets among them are not to be shown with the other settings.
            otherwise: others
                .map(|(_, name)| (name.to_owned(), settings.text(name, "")))
                .filter(|(name, _)| !matches!(&**name, "cms.api.enabled" | "cms.api.allowed"))
                .collect(),
        }
    }

    /// Whether whoever connects from there is listened to.
    #[must_use]
    pub fn lets_in(&self, address: IpAddr) -> bool {
        self.allowed
            .iter()
            .any(|entry| match entry.split_once('/') {
                None => entry.parse::<IpAddr>().is_ok_and(|it| it == address),
                Some((network, length)) => {
                    let network = network.parse::<IpAddr>().ok();
                    let parts = network.zip(length.parse().ok());
                    parts.is_some_and(|(network, length)| holds(network, length, address))
                }
            })
    }
}

/// Whether an address is in a network, of which so many bits are the same.
fn holds(network: IpAddr, length: u32, address: IpAddr) -> bool {
    let (differs, size) = match (network, address) {
        (IpAddr::V4(one), IpAddr::V4(other)) => {
            (u128::from(one.to_bits() ^ other.to_bits()), 32_u32)
        }
        (IpAddr::V6(one), IpAddr::V6(other)) => (one.to_bits() ^ other.to_bits(), 128),
        _ => return false,
    };
    let rest = size.checked_sub(length);
    // With none to compare, all of that kind belong.
    rest.is_some_and(|rest| differs.checked_shr(rest).is_none_or(|differs| differs == 0))
}

/// What the table says, or the settings where it does not.
#[derive(Debug, Clone, Default)]
struct Said(HashMap<String, String>);

impl Said {
    fn whole(&self, name: &str, usual: i32) -> i32 {
        let text = self.0.get(name).map_or("", String::as_str).trim();
        text.parse().unwrap_or(usual)
    }

    fn has(&self, name: &str, usual: bool) -> bool {
        let text = self.0.get(name).map_or("", String::as_str).trim();
        match text.to_lowercase().as_str() {
            "1" | "true" => true,
            "0" | "false" => false,
            _ => usual,
        }
    }

    fn pace(&self) -> Option<Pace> {
        let every = self.whole("cms.api.rate_limit.refresh_period_ms", 1000);
        let most = self.whole("cms.api.rate_limit.limit_for_period", 120);
        self.has("cms.api.rate_limit.enabled", true).then(|| Pace {
            most: most.max(1).unsigned_abs(),
            every: Duration::from_millis(every.max(100).unsigned_abs().into()),
            patience: Duration::ZERO,
        })
    }
}

/// What is known of the table.
#[derive(Default)]
struct Known {
    said: Arc<Said>,
    /// Whoever may ask, as the table has them now.
    keys: Arc<HashMap<String, Key>>,
    at: Option<Instant>,
}

/// The hotel's own website, as it is listened to.
pub struct Website {
    care: WebsiteCare,
    rcon: Box<RconCare>,
    proxies: Proxies,
    store: Arc<dyn Store>,
    hotel: Sender<Message>,
    known: Mutex<Known>,
    notary: Notary,
    turns: Mutex<HashMap<String, (Turns, Instant)>>,
}

impl fmt::Debug for Website {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Website")
            .field("is_on", &self.care.is_on)
            .field("allowed", &self.care.allowed)
            .finish_non_exhaustive()
    }
}

/// An answer that comes to nothing, or to something else than was asked.
struct Stop(u16, Reply);

fn stop<T>(status: u16, why: &str) -> Result<T, Stop> {
    Err(Stop(status, Reply::refused(why)))
}

impl Website {
    /// Listens for the hotel that takes in these messages.
    #[must_use]
    pub fn new(
        care: WebsiteCare,
        rcon: Box<RconCare>,
        proxies: Proxies,
        store: Arc<dyn Store>,
        hotel: Sender<Message>,
    ) -> Self {
        Self {
            care,
            rcon,
            proxies,
            store,
            hotel,
            known: Mutex::default(),
            notary: Notary::default(),
            turns: Mutex::default(),
        }
    }

    /// Says what whoever runs the hotel had better know.
    pub fn warn(&self) {
        if !self.care.is_on {
            return;
        }
        let (_, keys) = self.known();
        tracing::info!(keys = keys.len(), allowed = ?self.care.allowed, "the website may ask at {INDEX}");
        if [
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
        ]
        .iter()
        .any(|here| self.care.lets_in(*here))
        {
            tracing::warn!(
                "cms.api.allowed lets in this machine. A proxy on it has to pass on who asks \
                 (X-Forwarded-For) and how (X-Forwarded-Proto)"
            );
        }
        if keys.is_empty() {
            tracing::warn!("nobody may ask at {INDEX} before cms.api.keys is in emulator_api");
        }
    }

    /// What the table says, and who may ask. When it cannot be read, what it said before holds.
    fn known(&self) -> (Arc<Said>, Arc<HashMap<String, Key>>) {
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if known.at.is_none_or(|at| at.elapsed() > FRESH) {
            let read = self.store.website_settings();
            if let Err(error) = &read {
                tracing::warn!(%error, "emulator_api cannot be read, so what was known of it holds");
            }
            if read.is_ok() || known.at.is_none() {
                let mut said = self.care.otherwise.clone();
                said.extend(read.unwrap_or_default());
                let written = |said: &HashMap<String, String>| said.get("cms.api.keys").cloned();
                let now = written(&said);
                if now != written(&known.said.0) {
                    known.keys = Arc::new(keys(&now.unwrap_or_default()));
                }
                known.said = Arc::new(Said(said));
            }
            known.at = Some(Instant::now());
        }
        (Arc::clone(&known.said), Arc::clone(&known.keys))
    }

    fn may_ask(&self, whoever: String, pace: Option<&Pace>) -> Result<(), Stop> {
        let Some(pace) = pace else {
            return Ok(());
        };
        let now = Instant::now();
        let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        if turns.len() >= MOST_COUNTED {
            turns.retain(|_, (_, last)| now.saturating_duration_since(*last) < FORGOTTEN);
            if turns.len() >= MOST_COUNTED {
                turns.clear();
            }
        }
        let turn = turns
            .entry(whoever)
            .or_insert_with(|| (Turns::new(pace, now), now));
        turn.1 = now;
        match turn.0.take(pace, now) {
            Some(_) => Ok(()),
            None => stop(429, "rate limited"),
        }
    }

    fn serve(&self, request: &WebRequest) -> Result<WebReply, Stop> {
        let peer = request.peer;
        let path = request.path.as_str();
        if !self.care.is_on {
            return stop(404, "cms api disabled");
        }
        if !self.care.lets_in(peer) {
            tracing::warn!(%peer, path, "the website may not ask from there: it is not in cms.api.allowed");
            return stop(403, "forbidden");
        }
        let (said, keys) = self.known();
        if said.has("cms.api.require_tls", false) && !request.has_tls && !is_as_good_as_tls(request)
        {
            return stop(403, "tls required");
        }
        let pace = said.pace();
        self.may_ask(self.whoever(request), pace.as_ref())?;
        let is_look = matches!(request.method.as_str(), "GET" | "HEAD");
        if path == COMMAND && request.method != "POST" {
            return stop(405, "use POST");
        }
        if path != COMMAND && !is_look {
            return stop(405, "use GET");
        }
        match path {
            INDEX => return Ok(told(200, &Index::default())),
            PING => return Ok(wrapped(200, &Reply::new(Outcome::Done, "pong"))),
            _ => {}
        }
        let longest = said.whole("cms.api.max_payload_bytes", 65_536);
        let longest = usize::try_from(longest).ok().filter(|&longest| longest > 0);
        if request.body.len() > longest.unwrap_or(65_536) {
            return stop(413, "payload too large");
        }
        let body = String::from_utf8_lossy(&request.body);
        let key = self.check(request, &body, &said, &keys)?;
        self.may_ask(format!("key:{}", key.id), pace.as_ref())?;
        if path == COMMANDS {
            let mut commands = Order::KEYS.to_vec();
            commands.retain(|command| may_ask(&key.scopes, command));
            commands.sort_unstable();
            return Ok(told(
                200,
                &Listed {
                    status: 0,
                    message: "",
                    commands,
                },
            ));
        }
        self.command(&body, key, peer)
    }

    fn check<'a>(
        &self,
        request: &WebRequest,
        body: &str,
        said: &Said,
        keys: &'a HashMap<String, Key>,
    ) -> Result<&'a Key, Stop> {
        let signed = Signed {
            key: request.header("x-cms-key"),
            at: request.header("x-cms-timestamp"),
            nonce: request.header("x-cms-nonce"),
            signature: request.header("x-cms-signature"),
        };
        let off = said.whole("cms.api.timestamp.skew.seconds", 300).max(1);
        let remembered = said.whole("cms.api.nonce.ttl.seconds", 600).max(off);
        let window = (off.into(), remembered.into());
        let checked = self.notary.check(keys, signed, body, unix_now(), window);
        checked.map_err(|doubt| {
            tracing::warn!(?doubt, key = signed.key, from = %request.peer, path = request.path, "the website is not believed");
            let status = if doubt == notary::Doubt::Again { 409 } else { 401 };
            Stop(status, Reply::refused("unauthorized"))
        })
    }

    fn command(&self, body: &str, key: &Key, from: IpAddr) -> Result<WebReply, Stop> {
        let asked: Map<String, Value> = if body.trim().is_empty() {
            Map::new()
        } else {
            let read = serde_json::from_str(body);
            read.or_else(|_| stop(400, "invalid json body"))?
        };
        let what = asked.get("key").and_then(as_text).unwrap_or_default();
        if what.trim().is_empty() {
            return stop(400, "missing command key");
        }
        if !may_ask(&key.scopes, &what) {
            tracing::warn!(key = key.id, what, %from, "the website asks what its key is not for");
            return stop(403, "command not in scope");
        }
        let nothing = Value::Object(Map::new());
        let data = match asked.get("data") {
            None | Some(Value::Null) => &nothing,
            Some(data) => data,
        };
        let reply = match Order::read(&what, data, &self.rcon) {
            // This is on a thread that may wait.
            Ok(order) => {
                let reply = Handle::current().block_on(pass_on(&self.hotel, order));
                if reply.is_none() {
                    tracing::error!(key = key.id, what, %from, "the website got no answer out of the hotel in time");
                }
                heard(reply)?
            }
            Err(reply) => reply,
        };
        let is_known = Order::KEYS.contains(&plain(&what).as_str());
        let status = match reply.outcome {
            _ if !is_known => 404,
            Outcome::Done => 200,
            Outcome::NoUser | Outcome::NoRoom => 404,
            Outcome::Failed => 500,
            Outcome::Refused | Outcome::TooPoor => 400,
        };
        // Not what came with it: that may be nobody's business.
        tracing::info!(key = key.id, what, %from, status, outcome = ?reply.outcome, "the website");
        Ok(wrapped(status, &reply))
    }

    /// Who asks, as far as asking too often goes: whoever a proxy on this machine names, or the other end.
    fn whoever(&self, request: &WebRequest) -> String {
        let peer = request.peer.to_string();
        if !is_here(request.peer) || !is_passed_on(request) {
            return peer;
        }
        let named = match request.header("x-forwarded-for") {
            "" => request.header("x-real-ip"),
            named => named,
        };
        let named = self.proxies.passed_on(named);
        named.map_or(peer, |named| format!("fwd:{named}"))
    }
}

impl Page for Website {
    fn answer(&self, request: &WebRequest) -> Option<WebReply> {
        if !matches!(request.path.as_str(), INDEX | PING | COMMANDS | COMMAND) {
            return None;
        }
        let reply = self.serve(request);
        Some(reply.unwrap_or_else(|Stop(status, reply)| wrapped(status, &reply)))
    }
}

fn is_here(address: IpAddr) -> bool {
    address == Ipv4Addr::LOCALHOST || address == Ipv6Addr::LOCALHOST
}

/// Whether a proxy says it asks for somebody else.
fn is_passed_on(request: &WebRequest) -> bool {
    ["x-forwarded-for", "x-real-ip", "forwarded"]
        .iter()
        .any(|name| request.has_header(name))
}

/// Whether nobody can have listened in: it comes from this machine, or from a proxy on it that was asked over TLS.
fn is_as_good_as_tls(request: &WebRequest) -> bool {
    let how = request.header("x-forwarded-proto");
    let how = how.split(',').next().unwrap_or_default().trim();
    is_here(request.peer) && (!is_passed_on(request) || how.eq_ignore_ascii_case("https"))
}

/// What can be asked at all.
#[derive(Serialize)]
struct Index {
    status: u8,
    message: &'static str,
    service: &'static str,
    version: u8,
    endpoints: [Endpoint; 4],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Endpoint {
    method: &'static str,
    path: &'static str,
    requires_key: bool,
    description: &'static str,
}

impl Default for Index {
    fn default() -> Self {
        let endpoint = |method, path, requires_key, description| Endpoint {
            method,
            path,
            requires_key,
            description,
        };
        Self {
            status: 0,
            message: "",
            service: "cms-api",
            version: 1,
            endpoints: [
                endpoint("GET", INDEX, false, "This index of available calls."),
                endpoint("GET", PING, false, "Liveness probe; returns pong."),
                endpoint(
                    "GET",
                    COMMANDS,
                    true,
                    "List the commands your key is scoped for.",
                ),
                endpoint(
                    "POST",
                    COMMAND,
                    true,
                    "Dispatch a command: body {key, data}.",
                ),
            ],
        }
    }
}

#[derive(Serialize)]
struct Listed {
    status: u8,
    message: &'static str,
    commands: Vec<&'static str>,
}

/// What the hotel said. If that is nothing, what was asked may still be done, which is not what 500 says.
fn heard(reply: Option<Reply>) -> Result<Reply, Stop> {
    let why = "no answer in time, it may still be done";
    reply.ok_or_else(|| Stop(504, Reply::new(Outcome::Failed, why)))
}

fn told(status: u16, what: &impl Serialize) -> WebReply {
    json(status, crate::rcon::json(what))
}

fn wrapped(status: u16, reply: &Reply) -> WebReply {
    json(status, reply.json())
}

fn json(status: u16, body: String) -> WebReply {
    WebReply {
        status,
        headers: vec![("Content-Type", "application/json; charset=utf-8".to_owned())],
        body: body.into_bytes(),
    }
}

fn unix_now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
    })
}

#[cfg(test)]
mod tests {
    use super::{Stop, heard};
    use crate::rcon::Reply;

    #[test]
    fn a_hotel_that_says_nothing_has_not_said_no() {
        assert!(matches!(heard(Some(Reply::failed())), Ok(reply) if reply == Reply::failed()));
        assert!(matches!(heard(None), Err(Stop(504, _))));
    }
}
