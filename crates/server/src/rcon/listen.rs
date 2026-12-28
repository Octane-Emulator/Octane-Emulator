//! Listening to websites, each connection on its own.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};

use super::care::{Pace, plain};
use super::frame::{Framer, Progress};
use super::{Order, RconCare, Reply, Waiting};
use crate::hotel::Message;

/// How long a website may take to say what it wants, and the hotel to do it.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long what is still coming in is thrown away, for the answer to get through.
const DRAINING: Duration = Duration::from_secs(1);
/// How many bytes are taken in at once.
const MOUTHFUL: usize = 8192;
/// How long nobody is let in after that went wrong.
const BREATHER: Duration = Duration::from_millis(100);

/// How often one address has asked something.
#[derive(Debug, Clone, Copy)]
struct Turns {
    since: Instant,
    /// Which stretch of time since then it is.
    stretch: u32,
    /// How many they have left in it. Below zero they have some of those after it.
    left: i64,
}

impl Turns {
    /// Takes one, and says how long to wait for it. `None` when that would be too long.
    fn take(&mut self, pace: &Pace, now: Instant) -> Option<Duration> {
        let passed = now.saturating_duration_since(self.since).as_nanos();
        let every = pace.every.as_nanos().max(1);
        let stretch = u32::try_from(passed.checked_div(every)?).unwrap_or(u32::MAX);
        let most = i64::from(pace.most.max(1));
        let gone = stretch.saturating_sub(self.stretch);
        self.stretch = stretch;
        let earned = most.saturating_mul(gone.into());
        self.left = self.left.saturating_add(earned).min(most);
        let wait = if self.left > 0 {
            Duration::ZERO
        } else {
            let behind = self.left.unsigned_abs().checked_div(most.unsigned_abs())?;
            let whole = u32::try_from(behind).ok()?.saturating_add(1);
            let next = pace.every.checked_mul(stretch.saturating_add(whole))?;
            next.saturating_sub(now.saturating_duration_since(self.since))
        };
        if wait > pace.patience {
            return None;
        }
        self.left = self.left.saturating_sub(1);
        Some(wait)
    }
}

/// What everybody who comes in needs.
struct Desk {
    care: Box<RconCare>,
    hotel: Sender<Message>,
    /// Only addresses that are listened to are in it, so it stays small.
    turns: Mutex<HashMap<IpAddr, Turns>>,
}

/// Listens to websites for the hotel that takes in these messages, until it is stopped.
pub(crate) async fn listen(listener: TcpListener, care: Box<RconCare>, hotel: Sender<Message>) {
    care.warn();
    let desk = Arc::new(Desk {
        care,
        hotel,
        turns: Mutex::default(),
    });
    loop {
        match listener.accept().await {
            Ok((stream, from)) => {
                let desk = Arc::clone(&desk);
                tokio::spawn(async move { desk.serve(stream, from).await });
            }
            Err(error) => {
                tracing::warn!(%error, "nobody can be let in at RCON");
                sleep(BREATHER).await;
            }
        }
    }
}

/// What a website has sent.
enum Received {
    Whole(Vec<u8>),
    Garbled,
    TooLong,
    /// It has gone before it was done.
    Nothing,
}

async fn receive(stream: &mut TcpStream, longest: usize) -> Received {
    let mut framer = Framer::default();
    let mut received = Vec::new();
    loop {
        received.reserve(MOUTHFUL);
        match stream.read_buf(&mut received).await {
            Ok(0) | Err(_) => return Received::Nothing,
            Ok(_) if received.len() > longest => return Received::TooLong,
            Ok(_) => {}
        }
        match framer.look(&received) {
            Progress::Partial => {}
            Progress::Garbled => return Received::Garbled,
            Progress::Whole(end) => {
                received.truncate(end);
                return Received::Whole(received);
            }
        }
    }
}

/// What a value is as a text, as the emulator would have it.
fn as_text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(_) | Value::Bool(_) => Some(value.to_string()),
        Value::Array(values) => match values.as_slice() {
            [value] => as_text(value),
            _ => None,
        },
        Value::Null | Value::Object(_) => None,
    }
}

/// Whether two texts are the same, which takes as long whichever they are.
fn is_same(one: &str, other: &str) -> bool {
    let (one, other) = (Sha256::digest(one), Sha256::digest(other));
    let differences = one.iter().zip(other.iter());
    differences.fold(0, |all, (one, other)| all | (one ^ other)) == 0
}

impl Desk {
    async fn serve(&self, mut stream: TcpStream, from: SocketAddr) {
        let from = from.ip().to_canonical();
        if !self.care.listens_to(from) {
            tracing::warn!(%from, "RCON does not listen to them: they are not in rcon.allowed");
            return;
        }
        let received = timeout(PATIENCE, receive(&mut stream, self.care.longest)).await;
        let reply = match received {
            Ok(Received::Whole(sent)) => self.answer(&sent, from).await,
            Ok(Received::Garbled) => Reply::refused("invalid request"),
            Ok(Received::TooLong) => {
                tracing::warn!(%from, most = self.care.longest, "what was sent to RCON is too long");
                Reply::refused("payload too large")
            }
            Ok(Received::Nothing) | Err(_) => return,
        };
        if stream.write_all(reply.json().as_bytes()).await.is_err() {
            return;
        }
        if stream.shutdown().await.is_ok() {
            // Letting go of them with something unread would take the answer back.
            let mut nowhere = tokio::io::sink();
            let drain = tokio::io::copy(&mut stream, &mut nowhere);
            drop(timeout(DRAINING, drain).await);
        }
    }

    async fn answer(&self, sent: &[u8], from: IpAddr) -> Reply {
        let sent = String::from_utf8_lossy(sent);
        let request: Option<Map<String, Value>> = serde_json::from_str(&sent).ok();
        let Some(request) = request else {
            return Reply::refused("invalid request");
        };
        let Some(key) = request.get("key").and_then(as_text) else {
            return Reply::refused("invalid request");
        };
        let secret = &self.care.secret.0;
        let given = request.get("secret").and_then(Value::as_str);
        if !secret.is_empty() && !given.is_some_and(|given| is_same(given, secret)) {
            tracing::warn!(%from, key, "RCON is asked without the secret, or with another");
            return Reply::refused("unauthorized");
        }
        let Some(data) = request.get("data") else {
            return Reply::refused("invalid request");
        };
        if !self.has_turn(from).await {
            tracing::warn!(%from, "RCON is asked too often");
            return Reply::refused("rate limited");
        }
        if self.care.disabled.contains(&plain(key.trim())) {
            tracing::warn!(%from, key, "RCON is asked for what is in rcon.disabled_commands");
            return Reply::refused("command disabled");
        }
        let reply = match Order::read(&key, data, &self.care) {
            Ok(order) => self.pass_on(order).await,
            Err(reply) => reply,
        };
        // Not what came with it: that may be nobody's business.
        tracing::info!(%from, key, outcome = ?reply.outcome, "RCON");
        reply
    }

    async fn has_turn(&self, from: IpAddr) -> bool {
        let Some(pace) = &self.care.pace else {
            return true;
        };
        let now = Instant::now();
        let wait = {
            let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
            let turns = turns.entry(from).or_insert(Turns {
                since: now,
                stretch: 0,
                left: pace.most.into(),
            });
            turns.take(pace, now)
        };
        match wait {
            Some(Duration::ZERO) => true,
            Some(wait) => {
                sleep(wait).await;
                true
            }
            None => false,
        }
    }

    /// Has the hotel do something, and waits for what comes of it.
    async fn pass_on(&self, order: Order) -> Reply {
        let (answer, answered) = oneshot::channel();
        let order = Message::Ordered(Box::new(order), Waiting(answer));
        if self.hotel.send(order).is_err() {
            return Reply::failed();
        }
        match timeout(PATIENCE, answered).await {
            Ok(Ok(reply)) => reply,
            _ => Reply::failed(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Turns, is_same};
    use crate::rcon::care::Pace;

    const SECOND: Duration = Duration::from_secs(1);

    fn turns(most: u32, patience: Duration) -> impl FnMut(Duration) -> Option<Duration> {
        let pace = Pace {
            most,
            every: SECOND,
            patience,
        };
        let since = Instant::now();
        let mut turns = Turns {
            since,
            stretch: 0,
            left: most.into(),
        };
        move |after| turns.take(&pace, since.checked_add(after)?)
    }

    #[test]
    fn turns_are_new_each_second_and_do_not_add_up() {
        let mut take = turns(2, Duration::ZERO);
        let now = Some(Duration::ZERO);
        assert_eq!([take(SECOND / 2), take(SECOND / 2)], [now, now]);
        assert_eq!(take(SECOND / 2), None);
        assert_eq!([take(SECOND * 9), take(SECOND * 9)], [now, now]);
        assert_eq!(take(SECOND * 9), None);
    }

    #[test]
    fn whoever_is_patient_waits_for_a_turn() {
        let mut take = turns(1, SECOND * 2);
        assert_eq!(take(Duration::ZERO), Some(Duration::ZERO));
        assert_eq!(take(SECOND / 4), Some(SECOND * 3 / 4));
        assert_eq!(take(SECOND / 4), Some(SECOND * 7 / 4));
        assert_eq!(take(SECOND / 4), None);
        assert_eq!(take(SECOND), Some(SECOND * 2));
    }

    #[test]
    fn a_secret_is_the_same_or_not() {
        assert!(is_same("secret", "secret"));
        assert!(!is_same("secret", "secre"));
        assert!(!is_same("", "secret"));
    }
}
