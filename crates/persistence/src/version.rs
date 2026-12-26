//! A migration's version: the moment it was written, to the second.
//!
//! Sequential numbering is the obvious scheme and the wrong one for a project with branches: two
//! people both write migration 279, both are right, and one of them has to rename theirs and
//! whatever referred to it. A timestamp cannot collide in practice and needs no coordination, which
//! is why the reference implementation's 278 migrations all carry one.
//!
//! The digits are checked for being a plausible moment, not merely digits. A version is what
//! migrations are *ordered* by, so a typo in the month sorts a migration into the wrong place and
//! is better caught at startup than after it has run.

use std::fmt;

/// How many digits a version has: `YYYYMMDDHHMMSS`.
pub const DIGITS: usize = 14;

/// A migration's version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version(u64);

/// Why a version was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VersionError {
    /// Not exactly [`DIGITS`] characters.
    #[error("a version has exactly {DIGITS} digits")]
    Length,
    /// Not all digits.
    #[error("a version is digits only")]
    NotDigits,
    /// Digits, but not a moment that exists.
    #[error("the version is not a plausible moment: {field} is out of range")]
    Implausible {
        /// Which part of the timestamp is wrong.
        field: &'static str,
    },
}

impl Version {
    /// Reads a version from its fourteen digits.
    ///
    /// # Errors
    ///
    /// [`VersionError`] when it is not fourteen digits, or not a moment that could exist. The day
    /// is checked against 31 rather than against the month's real length: this is a guard against a
    /// typo in something used for ordering, not a calendar.
    pub fn parse(text: &str) -> Result<Self, VersionError> {
        if text.len() != DIGITS {
            return Err(VersionError::Length);
        }
        if !text.bytes().all(|byte| byte.is_ascii_digit()) {
            return Err(VersionError::NotDigits);
        }

        let digits = text.parse::<u64>().map_err(|_| VersionError::NotDigits)?;
        let version = Self(digits);

        for (field, value, low, high) in [
            ("the year", version.year(), 2000, 2100),
            ("the month", version.month(), 1, 12),
            ("the day", version.day(), 1, 31),
            ("the hour", version.hour(), 0, 23),
            ("the minute", version.minute(), 0, 59),
            ("the second", version.second(), 0, 59),
        ] {
            if value < low || value > high {
                return Err(VersionError::Implausible { field });
            }
        }

        Ok(version)
    }

    /// The version as the number its digits spell, which is also its order.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// The year.
    #[must_use]
    pub const fn year(self) -> u64 {
        self.field(10_000_000_000, 10_000)
    }

    /// The month.
    #[must_use]
    pub const fn month(self) -> u64 {
        self.field(100_000_000, 100)
    }

    /// The day of the month.
    #[must_use]
    pub const fn day(self) -> u64 {
        self.field(1_000_000, 100)
    }

    /// The hour.
    #[must_use]
    pub const fn hour(self) -> u64 {
        self.field(10_000, 100)
    }

    /// The minute.
    #[must_use]
    pub const fn minute(self) -> u64 {
        self.field(100, 100)
    }

    /// The second.
    #[must_use]
    pub const fn second(self) -> u64 {
        self.field(1, 100)
    }

    /// One field of the timestamp: divide the digits down to it, then take its width.
    #[expect(
        clippy::integer_division,
        reason = "dividing the digits down to a field is exactly what is wanted"
    )]
    const fn field(self, divisor: u64, modulus: u64) -> u64 {
        (self.0 / divisor) % modulus
    }
}

/// Prints the fourteen digits, including any leading zero, so a version reads as it is written in
/// the file name it came from.
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:0DIGITS$}", self.0)
    }
}
