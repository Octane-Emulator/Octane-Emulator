//! Closing the hotel for maintenance: nobody below a rank gets in, and those who are in are told in
//! time and then sent home.

use std::time::Duration;

use polaris_protocol::{Header, Packet, PacketWriter, WriteError};

use crate::command::packet::alert;
use crate::date::DateFormat;

const CLOSED: Header = Header::new(2771);
const REFUSED: Header = Header::new(3728);

/// The setting that says whether it is closed.
pub const IS_ON: &str = "hotel.maintenance.enabled";
/// What is said of it.
pub const MESSAGE: &str = "hotel.maintenance.message";
/// The lowest rank that is let in.
pub const LOWEST_RANK: &str = "hotel.maintenance.min_rank";
/// Since when it is closed.
pub const SINCE: &str = "hotel.maintenance.since";
/// For how many minutes that is likely to be.
pub const EXPECTED: &str = "hotel.maintenance.expected_minutes";

/// What is said of it where nobody has said anything else.
pub const USUAL_MESSAGE: &str =
    "The hotel is currently undergoing maintenance. Please try again later.";
/// The longest that can be said of it.
pub const LONGEST_MESSAGE: usize = 200;
/// The longest people are told before it closes, in minutes.
pub const MOST_MINUTES: i32 = 120;
/// How often it is looked how much longer it is.
pub const TICK: Duration = Duration::from_secs(60);

/// How many minutes are left when people are told again.
const REMINDERS: [i64; 7] = [30, 15, 10, 5, 3, 2, 1];

/// Whether the hotel is closed for maintenance, and what goes with that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Maintenance {
    /// Whether it is.
    pub is_on: bool,
    /// The lowest rank that is let in while it is.
    pub lowest_rank: i32,
    /// What is said of it.
    pub message: String,
    /// Since when it is, in seconds since 1970, or 0.
    pub since: i64,
    /// For how many minutes that is likely to be.
    pub expected_minutes: i64,
}

impl Default for Maintenance {
    fn default() -> Self {
        Self {
            is_on: false,
            lowest_rank: 5,
            message: USUAL_MESSAGE.to_owned(),
            since: 0,
            expected_minutes: 15,
        }
    }
}

impl Maintenance {
    /// Whether somebody of a rank gets in.
    #[must_use]
    pub const fn lets_in(&self, rank: i32) -> bool {
        !self.is_on || rank >= self.lowest_rank
    }

    /// Closes the hotel, or opens it again, and says so in other words from now on if there are any.
    /// Gives back what is to be written down of it.
    pub fn switch(
        &mut self,
        is_on: bool,
        message: Option<&str>,
        now: i64,
    ) -> Vec<(&'static str, String)> {
        let mut settings = Vec::new();
        if is_on && !self.is_on {
            self.since = now;
            settings.push((SINCE, now.to_string()));
        }
        self.is_on = is_on;
        settings.push((IS_ON, if is_on { "1" } else { "0" }.to_owned()));
        let message = message.map(super::normal).filter(|text| !text.is_empty());
        if let Some(message) = message {
            self.message = super::cut(message, LONGEST_MESSAGE);
            settings.push((MESSAGE, self.message.clone()));
        }
        settings
    }

    /// When it is likely to open again, in seconds since 1970. When that is over it is any minute.
    #[must_use]
    pub fn opens_at(&self, now: i64) -> i64 {
        let expected = self.expected_minutes.max(0).saturating_mul(60);
        let expected = if self.since > 0 {
            self.since.saturating_add(expected)
        } else {
            0
        };
        if expected > now {
            expected
        } else {
            now.saturating_add(60)
        }
    }

    /// The hotel is closed, and when it is likely to open. Somebody is told whether they are sent home.
    ///
    /// # Errors
    ///
    /// None that can happen: the packet is of one size.
    pub fn closed(
        &self,
        is_sent_home: bool,
        now: i64,
        timezone: &str,
    ) -> Result<Packet, WriteError> {
        let mut packet = PacketWriter::new(CLOSED);
        self.write_clock(&mut packet, now, timezone);
        packet.write_bool(is_sent_home);
        Packet::seal(packet)
    }

    /// Somebody is not let in. They are told what the hotel has to say of it, or when it opens.
    ///
    /// # Errors
    ///
    /// [`WriteError`] when what the hotel has to say is too long to send.
    pub fn refused(&self, now: i64, timezone: &str) -> Result<Packet, WriteError> {
        if self.message != USUAL_MESSAGE {
            return alert(&self.message);
        }
        let mut packet = PacketWriter::new(REFUSED);
        self.write_clock(&mut packet, now, timezone);
        Packet::seal(packet)
    }

    fn write_clock(&self, packet: &mut PacketWriter, now: i64, timezone: &str) {
        let at = self.opens_at(now);
        for part in DateFormat::new("HH:mm").write(at, timezone).split(':') {
            packet.write_i32(part.parse().unwrap_or(0));
        }
    }
}

/// How many minutes it is until then, the last one counting for as long as there is anything of it.
#[must_use]
pub fn minutes_left(until: i64, now: i64) -> i64 {
    until
        .saturating_sub(now)
        .max(0)
        .saturating_add(59)
        .div_euclid(60)
}

/// Whether people are told again when there are so many minutes left.
#[must_use]
pub fn is_reminder(minutes: i64) -> bool {
    REMINDERS.contains(&minutes)
}

#[cfg(test)]
mod tests {
    use super::{Maintenance, is_reminder, minutes_left};

    #[test]
    fn it_is_closed_since_the_first_time_somebody_said_so() {
        let mut maintenance = Maintenance::default();
        assert!(maintenance.lets_in(1));
        let written = maintenance.switch(true, Some("  New rooms! "), 100);
        assert_eq!(
            written,
            [
                ("hotel.maintenance.since", "100".to_owned()),
                ("hotel.maintenance.enabled", "1".to_owned()),
                ("hotel.maintenance.message", "New rooms!".to_owned()),
            ]
        );
        assert!(!maintenance.lets_in(4));
        assert!(maintenance.lets_in(5));
        maintenance.switch(true, Some(" "), 200);
        assert_eq!(
            (maintenance.since, &*maintenance.message),
            (100, "New rooms!")
        );
    }

    #[test]
    fn it_opens_any_minute_once_it_should_have() {
        let mut maintenance = Maintenance::default();
        assert_eq!(maintenance.opens_at(1000), 1060);
        maintenance.switch(true, None, 1000);
        assert_eq!(maintenance.opens_at(1000), 1900);
        assert_eq!(maintenance.opens_at(1900), 1960);
    }

    #[test]
    fn people_are_told_again_when_it_is_nearly_time() {
        assert_eq!(minutes_left(600, 0), 10);
        assert_eq!(minutes_left(601, 0), 11);
        assert_eq!(minutes_left(5, 10), 0);
        assert!(is_reminder(10));
        assert!(!is_reminder(11));
    }
}
