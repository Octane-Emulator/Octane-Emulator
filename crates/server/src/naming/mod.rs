//! Taking another name, and paying to be allowed to.

pub mod packet;
pub mod records;
pub(crate) mod table;

use crate::house::Settings;

/// Everything a name can be written with.
const LETTERS: &str = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890_-=!?@:,.";
/// How many seconds a day has.
const DAY: i64 = 86_400;

/// What is settled about paying for another name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NamingCare {
    /// What it costs, if it can be paid for at all.
    pub price: Option<i32>,
    /// How many days somebody keeps a name before they can pay for the next.
    pub pause: i64,
    /// How many names they had before are kept from everybody else, or 0 to let those go.
    pub kept: i32,
}

impl NamingCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let is_sold = settings.flag("users.name_change.paid.enabled", false);
        let price: i32 = settings.number("users.name_change.paid.credits", 0);
        let pause: i64 = settings.number("users.name_change.paid.cooldown_days", 30);
        Self {
            price: is_sold.then_some(price.max(0)),
            pause: pause.max(0),
            kept: kept_names(settings),
        }
    }

    /// How many days it takes until somebody can pay again who has last changed theirs then, or 0 when they can now.
    #[must_use]
    pub fn days_left(self, last_change: i64, now: i64) -> i32 {
        if last_change <= 0 || self.pause == 0 || self.price.is_none() {
            return 0;
        }
        let until = last_change.saturating_add(self.pause.saturating_mul(DAY));
        let left = until.saturating_sub(now).max(0);
        let days = left.saturating_add(DAY - 1).div_euclid(DAY);
        i32::try_from(days).unwrap_or(i32::MAX)
    }

    /// Why somebody cannot pay for another name, if they cannot, who may take one already or has so many days left.
    #[must_use]
    pub const fn refuses(self, is_allowed: bool, days: i32) -> Option<Sale> {
        match self.price {
            None => Some(Sale::NotSold),
            Some(_) if is_allowed => Some(Sale::Allowed),
            Some(_) if days > 0 => Some(Sale::TooSoon),
            Some(_) => None,
        }
    }
}

/// How many names that somebody had before are kept for them.
pub(crate) fn kept_names(settings: &Settings) -> i32 {
    settings
        .number("users.name_change.reserved_names", 0)
        .clamp(0, 100)
}

/// A name that somebody had before and nobody else can have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptName {
    /// Its number.
    pub id: i32,
    /// The name.
    pub name: String,
}

/// What is said of a name somebody would like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// They can have it.
    Free = 0,
    /// It is too short.
    TooShort = 2,
    /// It is too long.
    TooLong = 3,
    /// It has something in it that a name cannot have.
    Unfit = 4,
    /// Somebody has it.
    Taken = 5,
}

/// Whether a name is as long as one can be, or what is wrong with it.
#[must_use]
pub fn measure(name: &str) -> Verdict {
    match name.encode_utf16().count() {
        0..=2 => Verdict::TooShort,
        3..=15 => Verdict::Free,
        _ => Verdict::TooLong,
    }
}

/// Whether a name is made of what names are made of.
#[must_use]
pub fn is_written_well(name: &str) -> bool {
    name.chars().all(|letter| LETTERS.contains(letter))
}

/// What comes of paying to take another name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sale {
    /// They are allowed to now.
    Done = 0,
    /// It is not for sale.
    NotSold = 1,
    /// They have changed theirs too short a time ago.
    TooSoon = 2,
    /// They do not have that much.
    TooPoor = 3,
    /// They are allowed to already.
    Allowed = 4,
    /// It could not be written down.
    Failed = 5,
    /// As many of their old names are kept as can be, and one has to go first.
    Full = 6,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_of_a_day_is_waited_for_as_a_whole_one() {
        let care = NamingCare {
            price: Some(5),
            pause: 2,
            kept: 0,
        };
        let days = [0, 1, DAY, 2 * DAY - 1, 2 * DAY].map(|after| care.days_left(100, 100 + after));
        assert_eq!(days, [2, 2, 1, 1, 0]);
        assert_eq!(care.days_left(0, 5), 0);
        assert_eq!(NamingCare::default().days_left(100, 101), 0);
    }
}
