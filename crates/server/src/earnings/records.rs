//! What the window for what people have earned asks of the database.

use super::{Category, Reward, Steps};
use crate::club::{Joining, Membership};
use crate::pet::Fauna;
use crate::purse::{Booked, Booking, Currency};
use crate::shop::{Good, Receipt};
use crate::store::StoreError;

/// By what it is known that somebody has collected something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mark {
    /// The time it was for.
    Period(String),
    /// The steps up to this one.
    Steps(Steps),
}

/// What somebody gets for one time or one step.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prize {
    /// Money.
    pub pay: Vec<Booking>,
    /// A badge.
    pub badge: Option<String>,
    /// Pieces of furniture.
    pub pieces: Vec<Good>,
    /// Days in the club.
    pub days: i32,
}

impl Prize {
    /// What this is for somebody, or `None` when it has furniture that is not among these pieces.
    pub(super) fn of(user: i32, rewards: &[Reward], pieces: &[i32]) -> Option<Self> {
        let mut prize = Self::default();
        let mut pay = |currency, amount, reason| {
            prize
                .pay
                .push(Booking::grant(user, currency, amount, reason));
        };
        for reward in rewards {
            match reward {
                Reward::Credits(amount) => pay(Currency::CREDITS, *amount, "economy.api.credits"),
                Reward::Duckets(amount) => pay(Currency::DUCKETS, *amount, "economy.api.pixels"),
                Reward::Points(amount, currency) => {
                    pay(Currency::new(*currency), *amount, "economy.api.currency");
                }
                Reward::Badge(_) | Reward::Pieces(..) | Reward::Days(_) => {}
            }
        }
        for reward in rewards {
            match reward {
                Reward::Badge(badge) => prize.badge = Some(badge.clone()),
                Reward::Pieces(amount, piece) => {
                    let piece = pieces.contains(piece).then_some(*piece)?;
                    let good = Good::piece(piece, String::new());
                    let amount = usize::try_from(*amount).unwrap_or(0);
                    prize.pieces = std::iter::repeat_n(good, amount).collect();
                }
                Reward::Days(days) => prize.days = *days,
                Reward::Credits(_) | Reward::Duckets(_) | Reward::Points(..) => {}
            }
        }
        Some(prize)
    }

    /// The things in it, so many times over.
    #[must_use]
    pub fn goods(&self, times: i32) -> Vec<Good> {
        let badge = self.badge.clone().map(Good::Badge);
        let times = usize::try_from(times).unwrap_or(0);
        let pieces = std::iter::repeat_n(&self.pieces, times).flatten().cloned();
        badge.into_iter().chain(pieces).collect()
    }

    /// The money in it, so many times over.
    #[must_use]
    pub fn money(&self, times: i32) -> Vec<Booking> {
        let mut pay = self.pay.clone();
        for booking in &mut pay {
            booking.amount = booking.amount.saturating_mul(times);
        }
        pay
    }

    /// How somebody is in the club for the days in it, so many times over, who would be in it for a day like this.
    #[must_use]
    pub fn stay(&self, joining: &Joining, times: i32) -> Joining {
        let mut joining = *joining;
        joining.bill.days = self.days.saturating_mul(times);
        joining.bill.seconds = joining.bill.days.saturating_mul(86_400);
        joining
    }
}

/// Somebody collects something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// Who.
    pub user: i32,
    /// Out of which row.
    pub category: Category,
    /// For what.
    pub mark: Mark,
    /// What they get for one time or one step.
    pub prize: Prize,
    /// How they would be in the club, if there are days in it.
    pub club: Option<Joining>,
    /// When.
    pub now: i64,
}

/// What has come of it.
#[derive(Debug)]
pub enum Harvest {
    /// They have had it.
    Had,
    /// It cannot be theirs, so it is not written down that they have had it.
    Refused,
    /// They have it, and stand with the club like this if that has changed. The last says whether they are new to it.
    Done(Box<Receipt>, Option<(Membership, bool)>),
}

/// The questions about it.
pub trait EarningsRecords {
    /// Whether somebody has collected a row for that time.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn has_earned(&self, user: i32, category: Category, period: &str) -> Result<bool, StoreError>;

    /// How many of these steps somebody has not collected.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn earned_steps(&self, user: i32, category: Category, steps: Steps) -> Result<i32, StoreError>;

    /// Writes down that somebody has collected something, and gives it to them, or neither.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it could not be done.
    fn earn(&self, claim: &Claim, fauna: &Fauna) -> Result<Harvest, StoreError>;

    /// How many credits wired has for somebody in a row.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn wired_earnings(&self, user: i32, category: Category) -> Result<i32, StoreError>;

    /// Gives somebody just as many credits as wired has for them. `None` when it is not as many any more, or when they can
    /// have no more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it could not be done.
    fn take_wired_earnings(
        &self,
        user: i32,
        category: Category,
        credits: i32,
    ) -> Result<Option<Booked>, StoreError>;

    /// What the club owes somebody, by the names of the currencies.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn owed_paydays(&self, user: i32) -> Result<Vec<(String, i32)>, StoreError>;
}
