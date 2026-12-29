//! What people have earned, as the database has it.

use mysql::prelude::Queryable;
use mysql::{Row, TxOpts};

use super::records::{Claim, EarningsRecords, Harvest, Mark};
use super::{Category, Steps};
use crate::club::table as club;
use crate::pet::Fauna;
use crate::purse::table::book_within;
use crate::purse::{Booked, Booking, Currency};
use crate::shop::{Receipt, till};
use crate::store::{Columns, MySqlStore, StoreError};
use polaris_persistence::Prepared;

fn steps_left<C: Queryable>(
    conn: &mut Prepared<C>,
    user: i32,
    category: Category,
    steps: Steps,
) -> Result<i32, StoreError> {
    let last: Option<Option<i64>> = conn.exec_first(
        "SELECT MAX(CAST(SUBSTRING(period_key, ?) AS SIGNED)) FROM users_earnings_claims \
         WHERE user_id = ? AND category = ? AND period_key LIKE ?",
        (
            steps.prefix.len().saturating_add(1),
            user,
            category.key(),
            format!("{}%", steps.prefix),
        ),
    )?;
    let first = i64::from(steps.first);
    let first = last
        .flatten()
        .map_or(first, |last| first.max(last.saturating_add(1)));
    let left = i64::from(steps.now).saturating_sub(first).saturating_add(1);
    Ok(i32::try_from(left.max(0)).unwrap_or(i32::MAX))
}

impl EarningsRecords for MySqlStore {
    fn has_earned(&self, user: i32, category: Category, period: &str) -> Result<bool, StoreError> {
        let had: Option<i32> = self.conn()?.exec_first(
            "SELECT 1 FROM users_earnings_claims WHERE user_id = ? AND category = ? AND period_key = ? LIMIT 1",
            (user, category.key(), period),
        )?;
        Ok(had.is_some())
    }

    fn earned_steps(&self, user: i32, category: Category, steps: Steps) -> Result<i32, StoreError> {
        steps_left(&mut self.conn()?, user, category, steps)
    }

    fn earn(&self, claim: &Claim, fauna: &Fauna) -> Result<Harvest, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let (times, period) = match &claim.mark {
            Mark::Period(period) => (1, period.clone()),
            Mark::Steps(steps) => {
                // Two who collect at once, one before a step and one after, would both have those between.
                let _: Option<i32> = work.exec_first(
                    "SELECT id FROM users WHERE id = ? FOR UPDATE",
                    (claim.user,),
                )?;
                let left = steps_left(&mut work, claim.user, claim.category, *steps)?;
                (left, format!("{}{}", steps.prefix, steps.now))
            }
        };
        let is_first = times > 0
            && {
                let claimed = work.exec_iter(
                "INSERT IGNORE INTO users_earnings_claims (user_id, category, period_key, claimed_at) \
                 VALUES (?, ?, ?, FROM_UNIXTIME(?))",
                (claim.user, claim.category.key(), period, claim.now),
            )?;
                claimed.affected_rows() == 1
            };
        if !is_first {
            work.rollback()?;
            return Ok(Harvest::Had);
        }
        let mut receipt = Receipt::default();
        let is_given = till::grant_within(
            &mut work,
            claim.user,
            &claim.prize.goods(times),
            fauna,
            (&mut receipt, claim.now),
        )?;
        let pay = claim.prize.money(times);
        for booking in pay {
            // One at a time: a row can pay in one currency twice, and those are two lines in the books.
            let line = book_within(&mut work, std::slice::from_ref(&booking))?.first();
            let Some(line) = line.filter(|_| is_given) else {
                work.rollback()?;
                return Ok(Harvest::Refused);
            };
            receipt.paid.push((booking.currency, booking.amount, line));
        }
        if !is_given {
            work.rollback()?;
            return Ok(Harvest::Refused);
        }
        let mut standing = None;
        if let Some(joining) = &claim.club {
            let joining = claim.prize.stay(joining, times);
            if let Some((is_new, _)) = club::join_within(&mut work, &joining)? {
                let membership = club::membership(&mut work, joining.user, joining.club)?;
                standing = Some((membership, is_new));
            }
        }
        work.commit()?;
        Ok(Harvest::Done(Box::new(receipt), standing))
    }

    fn wired_earnings(&self, user: i32, category: Category) -> Result<i32, StoreError> {
        let credits: Option<i32> = self.conn()?.exec_first(
            "SELECT credits FROM users_wired_earnings WHERE user_id = ? AND category = ? LIMIT 1",
            (user, category.key()),
        )?;
        Ok(credits.unwrap_or_default().max(0))
    }

    fn take_wired_earnings(
        &self,
        user: i32,
        category: Category,
        credits: i32,
    ) -> Result<Option<Booked>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let taken = work.exec_iter(
            "UPDATE users_wired_earnings SET credits = 0 WHERE user_id = ? AND category = ? AND credits = ?",
            (user, category.key(), credits),
        )?;
        let is_taken = taken.affected_rows() == 1;
        drop(taken);
        let reason = match category {
            Category::Agency => "earnings.wired.agency",
            Category::WiredChest => "earnings.wired.wired_chest",
            _ => "earnings.wired.games",
        };
        let booking = Booking::grant(user, Currency::CREDITS, credits, reason);
        let line = if is_taken {
            book_within(&mut work, &[booking])?.first()
        } else {
            None
        };
        if line.is_some() {
            work.commit()?;
        } else {
            work.rollback()?;
        }
        Ok(line)
    }

    fn owed_paydays(&self, user: i32) -> Result<Vec<(String, i32)>, StoreError> {
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT COALESCE(currency, '') AS currency, CAST(SUM(total_payout) AS SIGNED) AS amount \
             FROM logs_hc_payday WHERE user_id = ? AND claimed = 0 GROUP BY logs_hc_payday.currency",
            (user,),
        )?;
        rows.into_iter()
            .map(|row| {
                let mut row = Columns(row);
                let amount: i64 = row.get_or("amount", 0)?;
                let amount = i32::try_from(amount).unwrap_or(i32::MAX);
                Ok((row.get("currency")?, amount))
            })
            .collect()
    }
}
