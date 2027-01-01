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
use super::{Order, RconCare, Reply, Waiting, as_text};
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
pub(crate) struct Turns {
    since: Instant,
    /// Which stretch of time since then it is.
    stretch: u32,
    /// How many they have left in it. Below zero they have some of those after it.
    left: i64,
}

impl Turns {
    /// They have asked nothing so far.
    pub(crate) fn new(pace: &Pace, since: Instant) -> Self {
        Self {
            since,
            stretch: 0,
            left: pace.most.into(),
        }
    }

    /// Takes one, and says how long to wait for it. `None` when that would be too long.
    pub(crate) fn take(&mut self, pace: &Pace, now: Instant) -> Option<Duration> {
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
            Ok(Received::Whole(sent)) => match self.answer(&sent, from).await {
                Some(reply) => reply,
                None => return,
            },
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

    /// What they are told, or `None` if nobody knows what came of it.
    async fn answer(&self, sent: &[u8], from: IpAddr) -> Option<Reply> {
        let (key, order) = match self.order(sent, from).await {
            Ok(wanted) => wanted,
            Err(reply) => return Some(reply),
        };
        let reply = pass_on(&self.hotel, order).await;
        // Not what came with it: that may be nobody's business.
        if let Some(reply) = &reply {
            tracing::info!(%from, key, outcome = ?reply.outcome, "RCON");
        } else {
            tracing::error!(%from, key, "RCON got no answer out of the hotel in time");
        }
        reply
    }

    /// What they want, if they may want it.
    async fn order(&self, sent: &[u8], from: IpAddr) -> Result<(String, Order), Reply> {
        let sent = String::from_utf8_lossy(sent);
        let request: Option<Map<String, Value>> = serde_json::from_str(&sent).ok();
        let Some(request) = request else {
            return Err(Reply::refused("invalid request"));
        };
        let Some(key) = request.get("key").and_then(as_text) else {
            return Err(Reply::refused("invalid request"));
        };
        let secret = &self.care.secret.0;
        let given = request.get("secret").and_then(Value::as_str);
        if !secret.is_empty() && !given.is_some_and(|given| is_same(given, secret)) {
            tracing::warn!(%from, key, "RCON is asked without the secret, or with another");
            return Err(Reply::refused("unauthorized"));
        }
        let Some(data) = request.get("data") else {
            return Err(Reply::refused("invalid request"));
        };
        if !self.has_turn(from).await {
            tracing::warn!(%from, "RCON is asked too often");
            return Err(Reply::refused("rate limited"));
        }
        if self.care.disabled.contains(&plain(key.trim())) {
            tracing::warn!(%from, key, "RCON is asked for what is in rcon.disabled_commands");
            return Err(Reply::refused("command disabled"));
        }
        match Order::read(&key, data, &self.care) {
            Ok(order) => Ok((key, order)),
            Err(reply) => {
                tracing::info!(%from, key, outcome = ?reply.outcome, "RCON");
                Err(reply)
            }
        }
    }

    async fn has_turn(&self, from: IpAddr) -> bool {
        let Some(pace) = &self.care.pace else {
            return true;
        };
        let now = Instant::now();
        let wait = {
            let mut turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
            let turns = turns.entry(from).or_insert_with(|| Turns::new(pace, now));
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
}

/// Has the hotel do something, and waits for what comes of it.
///
/// There is no answer if none comes in time. What was asked may still be done then, so nobody is to hear that it was not: a
/// website would give back money that arrives all the same.
pub(crate) async fn pass_on(hotel: &Sender<Message>, order: Order) -> Option<Reply> {
    let (answer, answered) = oneshot::channel();
    let order = Message::Ordered(Box::new(order), Waiting(answer));
    if hotel.send(order).is_err() {
        return Some(Reply::failed());
    }
    timeout(PATIENCE, answered).await.ok()?.ok()
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "the tests are to fail then")]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Turns, is_same, pass_on};
    use crate::hotel::Message;
    use crate::rcon::care::Pace;
    use crate::rcon::{Order, Outcome};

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

    #[tokio::test]
    async fn nobody_hears_that_it_failed_when_nobody_knows() {
        let (hotel, orders) = std::sync::mpsc::channel();
        let clerk = std::thread::spawn(move || {
            // It may have been done by then, but nobody is left to say so.
            matches!(orders.recv(), Ok(Message::Ordered(..)))
        });
        let care = crate::rcon::RconCare::default();
        let order = || Order::read("updatecatalog", &serde_json::json!({}), &care).ok();
        let reply = pass_on(&hotel, order().unwrap()).await;
        assert!(reply.is_none(), "{reply:?}");
        assert!(clerk.join().unwrap());

        // A hotel that is gone never heard of it.
        let reply = pass_on(&hotel, order().unwrap()).await.unwrap();
        assert_eq!(reply.outcome, Outcome::Failed);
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
