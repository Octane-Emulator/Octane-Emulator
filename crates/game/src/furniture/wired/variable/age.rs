//! How long somebody has had a variable.

use super::subject::{Operand, Subject};
use crate::furniture::wired::setup::Quantifier;

/// The longest time that can be compared with, in whatever it is counted in.
const LONGEST: i32 = 1_000_000;

/// What a time is counted in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unit {
    /// Thousandths of a second.
    Millis,
    /// Seconds.
    #[default]
    Seconds,
    /// Minutes.
    Minutes,
    /// Hours.
    Hours,
    /// Days.
    Days,
    /// Weeks.
    Weeks,
    /// Months, all of which have thirty days.
    Months,
    /// Years, none of which is a leap year.
    Years,
}

impl Unit {
    /// The one with a number. Any there is none for is [`Seconds`](Self::Seconds).
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            0 => Self::Millis,
            2 => Self::Minutes,
            3 => Self::Hours,
            4 => Self::Days,
            5 => Self::Weeks,
            6 => Self::Months,
            7 => Self::Years,
            _ => Self::Seconds,
        }
    }

    /// Its number, in the client and in the database.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Millis => 0,
            Self::Seconds => 1,
            Self::Minutes => 2,
            Self::Hours => 3,
            Self::Days => 4,
            Self::Weeks => 5,
            Self::Months => 6,
            Self::Years => 7,
        }
    }

    /// How many thousandths of a second one is.
    #[must_use]
    pub const fn millis(self) -> i64 {
        const DAY: i64 = 86_400_000;
        match self {
            Self::Millis => 1,
            Self::Seconds => 1_000,
            Self::Minutes => 60_000,
            Self::Hours => 3_600_000,
            Self::Days => DAY,
            Self::Weeks => 7 * DAY,
            Self::Months => 30 * DAY,
            Self::Years => 365 * DAY,
        }
    }
}

/// A condition on how long ago something got a variable.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Age {
    /// The variable.
    pub what: Subject,
    /// Whether it has to be longer ago than that, and not less long.
    pub is_older: bool,
    /// Whether it is about when the variable changed last, and not about when it was got.
    pub is_since_change: bool,
    /// The time.
    pub time: Operand,
    /// What that is counted in.
    pub unit: Unit,
    /// Whether it has to be so for all that has it.
    pub quantifier: Quantifier,
}

impl Age {
    /// As near to so long as can be compared with.
    #[must_use]
    pub fn time(number: i32) -> i32 {
        number.clamp(0, LONGEST)
    }
}
