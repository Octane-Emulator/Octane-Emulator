//! What people may do in a day, in `users_settings`.

use mysql::TxOpts;

use super::records::RespectRecords;
use super::{Allowance, Refilled, Replenished};
use crate::purse::table::book_within;
use crate::purse::{Booking, Verdict};
use crate::store::{MySqlStore, StoreError};

/// Where it is kept when everybody last had their day's worth again.
const LAST_REFILL: &str = "hotel.refill.daily.last";

impl RespectRecords for MySqlStore {
    fn refill(&self, daily: Allowance, every: i64, now: i64) -> Result<Refilled, StoreError> {
        let mut conn = self.conn()?;
        let last: Option<String> = conn.exec_first(
            "SELECT `value` FROM emulator_settings WHERE `key` = ?",
            (LAST_REFILL,),
        )?;
        let last = last
            .and_then(|last| last.trim().parse().ok())
            .unwrap_or_default();
        if last > 0 && now.saturating_sub(last) <= every {
            return Ok(Refilled {
                at: last,
                is_new: false,
            });
        }
        let mut work = conn.transaction(TxOpts::default())?;
        work.exec_drop(
            "UPDATE users_settings SET daily_respect_points = ?, daily_pet_respect_points = ?, \
                 daily_respect_replenishes = ?",
            (daily.for_people, daily.for_pets, daily.replenishes),
        )?;
        work.exec_drop(
            "INSERT INTO emulator_settings (`key`, `value`) VALUES (?, ?) \
             ON DUPLICATE KEY UPDATE `value` = VALUES(`value`)",
            (LAST_REFILL, now.to_string()),
        )?;
        work.commit()?;
        Ok(Refilled {
            at: now,
            is_new: true,
        })
    }

    fn replenish(
        &self,
        user: i32,
        to: i32,
        price: Option<&Booking>,
    ) -> Result<Option<Replenished>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let paid = match price {
            None => None,
            Some(price) => {
                let price = std::slice::from_ref(price);
                let Verdict::Done(lines) = book_within(&mut work, price)? else {
                    work.rollback()?;
                    return Ok(None);
                };
                lines.into_iter().next()
            }
        };
        let written = work.exec_iter(
            "UPDATE users_settings SET daily_respect_points = ?, \
                 daily_respect_replenishes = daily_respect_replenishes - 1 \
             WHERE user_id = ? AND daily_respect_replenishes > 0 LIMIT 1",
            (to, user),
        )?;
        let is_done = written.affected_rows() > 0;
        drop(written);
        if !is_done {
            work.rollback()?;
            return Ok(None);
        }
        work.commit()?;
        Ok(Some(paid))
    }

    fn own_tags(&self, user: i32) -> Result<Option<String>, StoreError> {
        Ok(self.conn()?.exec_first(
            "SELECT tags FROM users_settings WHERE user_id = ? LIMIT 1",
            (user,),
        )?)
    }
}
