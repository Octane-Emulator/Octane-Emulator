//! Codes that stand for money or something out of the shop.

pub mod packet;
pub(crate) mod table;

use std::time::{Duration, Instant};

use crate::purse::{Booked, Booking, Currency, Purse};
use crate::shop::{Order, Receipt, Refusal};

/// How many codes somebody may try, and within how long.
const TRIES: u32 = 10;
const WHILE: Duration = Duration::from_secs(600);

/// What a code stands for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Voucher {
    /// Its number.
    pub id: i32,
    /// The code.
    pub code: String,
    /// The credits it is good for.
    pub credits: i32,
    /// How much it is good for of another currency.
    pub points: i32,
    /// Which that is.
    pub currency: i32,
    /// The offer in the shop it is good for, or 0.
    pub offer: i32,
    /// How many times it can be handed in, if that is above 0.
    pub times: i32,
    /// How many times anybody can, if that is above 0.
    pub times_each: i32,
}

/// Whether a code is still good for somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Validity {
    /// It is.
    Good,
    /// It has been handed in as often as it can be.
    UsedUp,
    /// They have handed it in as often as they may.
    EnoughForThem,
}

impl Voucher {
    /// How it stands when it has been handed in this often, and this often by somebody.
    #[must_use]
    pub fn validity(&self, times: i64, by_them: i64) -> Validity {
        if self.times > 0 && times >= i64::from(self.times) {
            Validity::UsedUp
        } else if self.times_each > 0 && by_them >= i64::from(self.times_each) {
            Validity::EnoughForThem
        } else {
            Validity::Good
        }
    }

    /// Whether there is room in a purse for what it is good for.
    #[must_use]
    pub fn fits(&self, purse: &Purse) -> bool {
        let fits =
            |currency, much: i32| much <= 0 || purse.amount(currency).checked_add(much).is_some();
        fits(Currency::CREDITS, self.credits) && fits(Currency::new(self.currency), self.points)
    }

    /// The money it is good for, for somebody.
    #[must_use]
    pub fn bookings(&self, user: i32) -> Vec<Booking> {
        [
            (
                Currency::new(self.currency),
                self.points,
                "economy.api.currency",
            ),
            (Currency::CREDITS, self.credits, "economy.api.credits"),
        ]
        .into_iter()
        .filter(|(_, much, _)| *much > 0)
        .map(|(currency, much, reason)| Booking::grant(user, currency, much, reason))
        .collect()
    }
}

/// Somebody who hands in a code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redemption {
    /// What the code stands for.
    pub voucher: Voucher,
    /// Who.
    pub user: i32,
    /// What they get out of the shop for it.
    pub order: Option<Order>,
    /// When, in seconds since 1970.
    pub now: i64,
}

/// What comes of it.
#[derive(Debug, Clone, PartialEq)]
pub enum Redeemed {
    /// They have what it is good for.
    Done {
        /// What they have got out of the shop.
        receipt: Box<Receipt>,
        /// What they have got of each currency, and what the books say of it.
        given: Vec<(Currency, i32, Booked)>,
    },
    /// It is not good any more.
    Not(Validity),
    /// They may not have what is in the shop for it. The code is as good as before.
    Refused(Refusal),
    /// There is no room for the money.
    TooMuch,
}

/// How many codes somebody has tried.
#[derive(Debug, Clone, Copy)]
pub struct Tries {
    since: Instant,
    count: u32,
}

impl Tries {
    /// Counts one more. Whether they may.
    pub fn one_more(tries: &mut Option<Self>, now: Instant) -> bool {
        let of = tries
            .take_if(|tries| now.saturating_duration_since(tries.since) < WHILE)
            .unwrap_or(Self {
                since: now,
                count: 0,
            });
        let count = of.count.saturating_add(1);
        *tries = Some(Self { count, ..of });
        count <= TRIES
    }

    /// Whether they are so long ago that they do not count.
    #[must_use]
    pub fn are_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since) >= WHILE
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Tries, Validity, Voucher};
    use crate::purse::{Currency, Purse};

    #[test]
    fn a_code_is_good_for_as_often_as_it_says() {
        let voucher = Voucher {
            times: 3,
            times_each: 2,
            ..Voucher::default()
        };
        assert_eq!(voucher.validity(2, 1), Validity::Good);
        assert_eq!(voucher.validity(2, 2), Validity::EnoughForThem);
        assert_eq!(voucher.validity(3, 2), Validity::UsedUp);
        let endless = Voucher {
            times: 0,
            times_each: -1,
            ..Voucher::default()
        };
        assert_eq!(endless.validity(1000, 1000), Validity::Good);
    }

    #[test]
    fn nobody_gets_more_than_a_purse_holds() {
        let purse = Purse::new([(Currency::CREDITS, i32::MAX - 5)]);
        let voucher = |credits| Voucher {
            credits,
            ..Voucher::default()
        };
        assert!(voucher(5).fits(&purse));
        assert!(!voucher(6).fits(&purse));
    }

    #[test]
    fn codes_cannot_be_guessed() {
        let start = Instant::now();
        let mut tries = None;
        for _ in 0..10 {
            assert!(Tries::one_more(&mut tries, start));
        }
        let later = |seconds| start.checked_add(Duration::from_secs(seconds));
        let (Some(soon), Some(late)) = (later(599), later(600)) else {
            return;
        };
        assert!(!Tries::one_more(&mut tries, soon));
        assert!(Tries::one_more(&mut tries, late));
    }
}
