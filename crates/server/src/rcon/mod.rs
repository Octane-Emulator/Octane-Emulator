//! RCON: what the hotel's own website has it do, over a port of its own.
//!
//! A website connects, sends one JSON object that says what is to be done with what, is answered with a number and a
//! text, and is let go. The names of what it asks and what it is told are the emulator's, so a website that works with
//! that one works with this.
//!
//! - [`care`] is what the settings say of it: who may come, with which secret, and how much they may give away.
//! - `listen` takes the connections, and `frame` finds the end of what is sent on them.
//! - [`order`] makes an [`Order`] of what was sent, through `data`, which is as easy to please as the emulator is.
//! - [`gift`] is what a website can have somebody given, money aside.
//! - [`reading`] is what the hotel can be told to read again, and [`errand`] what the staff do from their own window.
//! - [`records`] and [`bounty`] are what is asked of the database for it.
//!
//! What comes of an order is the hotel's to say, which answers through [`Waiting`].

pub mod bounty;
mod bounty_table;
pub mod care;
mod data;
pub mod errand;
mod frame;
pub mod gift;
pub(crate) mod listen;
pub mod order;
pub mod packet;
pub mod reading;
pub mod records;
mod table;
pub mod thing;

use serde::Serialize;
use serde_json::Value;
use tokio::sync::oneshot::Sender;

pub use care::RconCare;
pub use errand::Errand;
pub use gift::Gift;
pub use order::Order;

/// What came of what was asked, by the numbers a website knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// It is done.
    Done,
    /// It is not to be done.
    Refused,
    /// There is no such user, or they are not in the hotel.
    NoUser,
    /// There is no such room.
    NoRoom,
    /// Something went wrong.
    Failed,
    /// They do not have that much.
    TooPoor,
}

impl Outcome {
    const fn number(self) -> u8 {
        match self {
            Self::Done => 0,
            Self::Refused => 1,
            Self::NoUser => 2,
            Self::NoRoom => 3,
            Self::Failed => 4,
            Self::TooPoor => 5,
        }
    }
}

/// What a website is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// What came of it.
    pub outcome: Outcome,
    /// What there is to say to that.
    pub message: String,
}

#[derive(Serialize)]
struct Written<'a> {
    status: u8,
    message: &'a str,
}

impl Reply {
    /// This, with something to say to it.
    #[must_use]
    pub fn new(outcome: Outcome, message: impl Into<String>) -> Self {
        let message = message.into();
        Self { outcome, message }
    }

    /// It is done, and there is nothing to say.
    #[must_use]
    pub fn done() -> Self {
        Self::new(Outcome::Done, "")
    }

    /// It is done to somebody who was or was not in the hotel, which is said.
    #[must_use]
    pub fn done_to(is_here: bool) -> Self {
        Self::new(Outcome::Done, if is_here { "" } else { "offline" })
    }

    /// It is not to be done, because of this.
    #[must_use]
    pub fn refused(why: impl Into<String>) -> Self {
        Self::new(Outcome::Refused, why)
    }

    /// It broke down.
    #[must_use]
    pub fn failed() -> Self {
        Self::new(Outcome::Failed, "command failed")
    }

    /// There is nobody of this number.
    #[must_use]
    pub fn nobody() -> Self {
        Self::new(Outcome::NoUser, "user not found")
    }

    /// There is no room of this number.
    #[must_use]
    pub fn no_room() -> Self {
        Self::new(Outcome::NoRoom, "room not found")
    }

    /// As it is sent.
    #[must_use]
    pub fn json(&self) -> String {
        let written = Written {
            status: self.outcome.number(),
            message: &self.message,
        };
        json(&written)
    }
}

/// What a value is as a text, as the emulator would have it.
pub(crate) fn as_text(value: &Value) -> Option<String> {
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

/// Something as a website is told it.
pub(crate) fn json(told: &impl Serialize) -> String {
    let json = serde_json::to_string(told).unwrap_or_default();
    // The emulator does not send these as they are.
    json.replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// Whoever waits for an answer. If they get none, nobody knows what came of it, and they are told nothing.
#[derive(Debug)]
pub struct Waiting(pub(crate) Sender<Reply>);

impl Waiting {
    /// Answers them. They may have given up, which is nothing to the hotel.
    pub fn tell(self, reply: Reply) {
        self.0.send(reply).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, Reply};

    #[test]
    fn an_answer_is_a_number_and_a_text() {
        assert_eq!(Reply::done().json(), r#"{"status":0,"message":""}"#);
        let reply = Reply::new(Outcome::TooPoor, "\"<\r\u{2028}é");
        assert_eq!(
            reply.json(),
            "{\"status\":5,\"message\":\"\\\"<\\r\\u2028é\"}"
        );
    }
}
