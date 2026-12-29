//! People whose line drops, and who come back.
//!
//! For some seconds they stay where they are, and whoever has their ticket, or a new one, goes on with that. When the hotel
//! itself closes they can come back to the next one with a token they were given for it, if the hotel hands those out.

pub mod records;
mod table;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest as _, Sha256};

use crate::house::Settings;

/// The least a ticket that is put back is good for, in seconds: a page behind a proxy can take this long to load again.
const LEAST_FOR_TICKETS: i32 = 120;
/// How many bytes a token is made of.
const BYTES: usize = 32;
/// How long a token can be, as the client has it.
const LENGTH: std::ops::RangeInclusive<usize> = 43..=64;

/// How a hotel deals with people whose line drops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReturnCare {
    /// For how many seconds they are waited for. None, if that is zero or less.
    pub waits_for: i32,
    /// The effect they wear until then, if it is above zero.
    pub effect: i32,
    /// For how many seconds after the hotel has closed people can come back with a token, if they get one at all.
    pub tokens_last: Option<i32>,
}

impl ReturnCare {
    pub(crate) fn new(settings: &Settings) -> Self {
        let hands_out = settings.flag("session.recovery.enabled", false);
        let lasts = settings.number("session.recovery.ttl.seconds", 120);
        Self {
            waits_for: settings.number("session.reconnect.grace.seconds", 30),
            effect: settings.number("session.reconnect.effect.id", 170),
            tokens_last: hands_out.then(|| lasts.clamp(30, 600)),
        }
    }

    /// For how many seconds a ticket is good that is put back for somebody.
    #[must_use]
    pub fn ticket_lasts(self) -> i32 {
        self.waits_for.max(LEAST_FOR_TICKETS)
    }
}

/// What the database keeps of a token: enough to know it again, and nothing to come in with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mark(pub [u8; BYTES]);

impl Mark {
    /// That of a token a client comes with, unless it cannot be one.
    #[must_use]
    pub fn of(token: &str) -> Option<Self> {
        // The emulator counts as Java does, and what is no plain letter is no token anyhow.
        let length = token.encode_utf16().count();
        LENGTH
            .contains(&length)
            .then(|| Self(Sha256::digest(token.as_bytes()).into()))
    }
}

/// A new token, and what the database keeps of it. `None` when the machine has no chance to give.
#[must_use]
pub fn token() -> Option<(String, Mark)> {
    let mut bytes = [0; BYTES];
    getrandom::fill(&mut bytes)
        .inspect_err(|error| tracing::error!(%error, "nobody gets a token to come back with"))
        .ok()?;
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let mark = Mark::of(&token)?;
    Some((token, mark))
}

#[cfg(test)]
mod tests {
    use super::{Mark, token};

    #[test]
    fn a_token_is_known_again_and_no_other_is_like_it() {
        let made = token().map(|(token, mark)| (Mark::of(&token) == Some(mark), token.len()));
        assert_eq!(made, Some((true, 43)));
        assert_ne!(token(), token());
    }
}
