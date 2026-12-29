//! What people have collected of their earnings, as it is kept without a database.

use std::collections::BTreeSet;

use polaris_server::club::Joined;
use polaris_server::earnings::records::{Claim, EarningsRecords, Harvest, Mark};
use polaris_server::earnings::{Category, Steps};
use polaris_server::pet::Fauna;
use polaris_server::purse::{Booked, Booking, Currency, Verdict};
use polaris_server::rcon::bounty::BountyRecords as _;
use polaris_server::store::{Store as _, StoreError};

use crate::memory::Memory;

/// Who has collected which row for what, and the credits wired has for them.
#[derive(Debug, Default)]
pub(crate) struct Earnings {
    pub(crate) collected: BTreeSet<(i32, &'static str, String)>,
    pub(crate) wired: Vec<(i32, &'static str, i32)>,
}

impl Memory {
    fn left(&self, user: i32, category: Category, steps: Steps) -> Result<i32, StoreError> {
        let tables = self.tables()?;
        let is_left = |step: &i32| {
            let period = format!("{}{step}", steps.prefix);
            let kept = (user, category.key(), period);
            !tables.earnings.collected.contains(&kept)
        };
        let left = (steps.first..=steps.now).rev().take_while(is_left);
        Ok(i32::try_from(left.count()).unwrap_or(i32::MAX))
    }
}

impl EarningsRecords for Memory {
    fn has_earned(&self, user: i32, category: Category, period: &str) -> Result<bool, StoreError> {
        let kept = (user, category.key(), period.to_owned());
        Ok(self.tables()?.earnings.collected.contains(&kept))
    }

    fn earned_steps(&self, user: i32, category: Category, steps: Steps) -> Result<i32, StoreError> {
        self.left(user, category, steps)
    }

    fn earn(&self, claim: &Claim, fauna: &Fauna) -> Result<Harvest, StoreError> {
        let (times, period) = match &claim.mark {
            Mark::Period(period) => (1, period.clone()),
            Mark::Steps(steps) => (
                self.left(claim.user, claim.category, *steps)?,
                format!("{}{}", steps.prefix, steps.now),
            ),
        };
        let kept = (claim.user, claim.category.key(), period);
        if times == 0 || !self.tables()?.earnings.collected.insert(kept) {
            return Ok(Harvest::Had);
        }
        let goods = claim.prize.goods(times);
        let receipt = self.hand_goods(claim.user, &goods, fauna, claim.now)?;
        let mut receipt = receipt.unwrap_or_default();
        let pay = claim.prize.money(times);
        if let Verdict::Done(lines) = self.book(&pay)? {
            let paid = pay.iter().zip(lines);
            let paid = paid.map(|(pay, line)| (pay.currency, pay.amount, line));
            receipt.paid.extend(paid);
        }
        let club = match &claim.club {
            Some(joining) => match self.join_club(&claim.prize.stay(joining, times))? {
                Joined::Done {
                    membership, is_new, ..
                } => Some((membership, is_new)),
                Joined::TooPoor => None,
            },
            None => None,
        };
        Ok(Harvest::Done(Box::new(receipt), club))
    }

    fn wired_earnings(&self, user: i32, category: Category) -> Result<i32, StoreError> {
        let tables = self.tables()?;
        let mut wired = tables.earnings.wired.iter();
        let theirs = wired.find(|(who, row, _)| (*who, *row) == (user, category.key()));
        Ok(theirs.map_or(0, |(_, _, credits)| *credits))
    }

    fn take_wired_earnings(
        &self,
        user: i32,
        category: Category,
        credits: i32,
    ) -> Result<Option<Booked>, StoreError> {
        let mut tables = self.tables()?;
        let theirs = (user, category.key(), credits);
        if !tables.earnings.wired.contains(&theirs) {
            return Ok(None);
        }
        tables.earnings.wired.retain(|kept| *kept != theirs);
        let booking = Booking::grant(user, Currency::CREDITS, credits, "wired");
        Ok(tables.book_money(&[booking]).first())
    }

    fn owed_paydays(&self, user: i32) -> Result<Vec<(String, i32)>, StoreError> {
        let tables = self.tables()?;
        let owed = tables.owed.iter().filter(|(who, ..)| *who == user);
        Ok(owed
            .map(|(_, amount, currency)| (currency.clone(), *amount))
            .collect())
    }
}
