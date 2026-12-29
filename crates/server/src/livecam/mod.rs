//! The hotel's livecam: whoever is on the hotel's website sees one room after another, without being in the hotel.
//!
//! The website asks for a ticket, and a client that comes with it sees and does nothing else.

pub mod packet;
pub mod records;
pub(crate) mod table;

use std::collections::VecDeque;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest as _, Sha256};

use crate::house::Settings;

/// What a ticket to it begins with. One of somebody who comes in never does.
pub const PREFIX: &str = "livecam.";
/// How many tickets may wait to be used.
const MOST: usize = 2000;
/// How many of those may be of one person.
const MOST_EACH: usize = 5;
/// A longer ticket is not even looked at.
const LONGEST: usize = 128;

/// What the hotel's settings say of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LivecamCare {
    /// Whether there is one.
    pub is_on: bool,
    /// How long a room is shown, in seconds.
    pub turn: i32,
    /// How many may watch at once.
    pub viewers: usize,
    /// How many may from one address.
    pub viewers_each: usize,
    /// How long a ticket can be used, in seconds.
    pub ticket_lasts: i32,
    /// How long somebody may watch, in minutes.
    pub watch_lasts: i32,
}

impl Default for LivecamCare {
    fn default() -> Self {
        Self {
            is_on: false,
            turn: 30,
            viewers: 200,
            viewers_each: 3,
            ticket_lasts: 60,
            watch_lasts: 180,
        }
    }
}

impl LivecamCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let usual = Self::default();
        Self {
            is_on: settings.flag("hotel.livecam.enabled", usual.is_on),
            turn: settings
                .number("hotel.livecam.rotate.seconds", usual.turn)
                .clamp(10, 600),
            viewers: count(settings.number("hotel.livecam.viewers.max", 200), 2000),
            viewers_each: count(settings.number("hotel.livecam.viewers.per_ip", 3), 20),
            ticket_lasts: settings
                .number("hotel.livecam.ticket.ttl.seconds", usual.ticket_lasts)
                .clamp(10, 300),
            watch_lasts: settings
                .number("hotel.livecam.watch.max_minutes", usual.watch_lasts)
                .clamp(1, 1440),
        }
    }
}

fn count(number: i32, most: usize) -> usize {
    usize::try_from(number).unwrap_or_default().clamp(1, most)
}

struct Waiting {
    /// What it is known by: not the ticket itself, which nobody can read from here.
    mark: [u8; 32],
    user: i32,
    until: i64,
}

/// The tickets that have been handed out and not been used.
#[derive(Default)]
pub struct Tickets(VecDeque<Waiting>);

impl std::fmt::Debug for Tickets {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Tickets").field(&self.0.len()).finish()
    }
}

impl Tickets {
    /// A ticket for whoever is on the website, at this time in milliseconds since 1970. `None` if too many wait to be used,
    /// of theirs or of all.
    pub fn hand_out(&mut self, user: i32, now: i64, lasts: i32) -> Option<String> {
        self.0.retain(|waiting| now < waiting.until);
        let theirs = self.0.iter().filter(|waiting| waiting.user == user).count();
        if user <= 0 || self.0.len() >= MOST || theirs >= MOST_EACH {
            return None;
        }
        let mut bytes = [0; 32];
        getrandom::fill(&mut bytes)
            .inspect_err(|error| tracing::error!(%error, "no ticket to the livecam can be made"))
            .ok()?;
        let ticket = format!("{PREFIX}{}", URL_SAFE_NO_PAD.encode(bytes));
        self.0.push_back(Waiting {
            mark: mark(&ticket),
            user,
            until: now.saturating_add(i64::from(lasts).saturating_mul(1000)),
        });
        Some(ticket)
    }

    /// Whose ticket this is, if it can be used. After this it cannot be any more.
    pub fn take(&mut self, ticket: &str, now: i64) -> Option<i32> {
        if !ticket.starts_with(PREFIX) || ticket.encode_utf16().count() > LONGEST {
            return None;
        }
        let mark = mark(ticket);
        let at = self.0.iter().position(|waiting| waiting.mark == mark)?;
        let waiting = self.0.remove(at)?;
        (now < waiting.until).then_some(waiting.user)
    }
}

fn mark(ticket: &str) -> [u8; 32] {
    Sha256::digest(ticket.as_bytes()).into()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_ticket_is_good_for_once_and_not_for_long() {
        let mut tickets = Tickets::default();
        let one = tickets.hand_out(7, 0, 60).unwrap();
        assert_eq!(one.len(), PREFIX.len() + 43);
        assert_eq!(tickets.take(&one, 59_999), Some(7));
        assert_eq!(tickets.take(&one, 59_999), None, "used up");

        let late = tickets.hand_out(7, 0, 60).unwrap();
        assert_eq!(tickets.take(&late, 60_000), None);
        assert_eq!(tickets.take("livecam.nothing", 0), None);
    }

    #[test]
    fn nobody_fills_the_hotel_with_tickets() {
        let mut tickets = Tickets::default();
        assert_eq!(tickets.hand_out(0, 0, 60), None, "nobody");
        for _ in 0..5 {
            assert!(tickets.hand_out(7, 0, 60).is_some());
        }
        assert_eq!(tickets.hand_out(7, 0, 60), None);
        assert!(tickets.hand_out(8, 0, 60).is_some());
        assert!(tickets.hand_out(7, 60_000, 60).is_some(), "those are over");
        for user in 100..2099 {
            assert!(tickets.hand_out(user, 60_000, 60).is_some());
        }
        assert_eq!(tickets.hand_out(9, 60_000, 60), None);
    }
}
