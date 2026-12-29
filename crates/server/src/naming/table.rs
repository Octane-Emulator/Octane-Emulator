//! Names, in the database.

use mysql::TxOpts;

use super::records::NamingRecords;
use crate::purse::table::book_within;
use crate::purse::{Booked, Booking, Currency, Verdict};
use crate::store::{MySqlStore, StoreError};

/// What the database says when somebody has the name.
const DUPLICATE: u16 = 1062;

impl NamingRecords for MySqlStore {
    fn is_called(&self, name: &str) -> Result<bool, StoreError> {
        let found: Option<i32> = self
            .conn()?
            .exec_first("SELECT id FROM users WHERE username = ? LIMIT 1", (name,))?;
        Ok(found.is_some())
    }

    fn take_name(&self, user: i32, old: &str, new: &str, now: i64) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let taken = work
            .exec_iter(
                "UPDATE users SET username = ? WHERE id = ? LIMIT 1",
                (new, user),
            )
            .map(|taken| taken.affected_rows());
        match taken {
            Err(mysql::Error::MySqlError(error)) if error.code == DUPLICATE => return Ok(false),
            taken => {
                if taken? != 1 {
                    return Ok(false);
                }
            }
        }
        for (change, values) in [
            (
                "UPDATE users_settings SET allow_name_change = '0' WHERE user_id = ? LIMIT 1",
                vec![user.into()],
            ),
            (
                "UPDATE rooms SET owner_name = ? WHERE owner_id = ?",
                vec![new.into(), user.into()],
            ),
            (
                "INSERT INTO namechange_log (user_id, old_name, new_name, timestamp) VALUES (?, ?, ?, ?)",
                vec![user.into(), old.into(), new.into(), now.into()],
            ),
        ] {
            let values: Vec<mysql::Value> = values;
            work.exec_drop(change, values)?;
        }
        work.commit()?;
        Ok(true)
    }

    fn last_naming(&self, user: i32) -> Result<i64, StoreError> {
        let last: Option<Option<i64>> = self.conn()?.exec_first(
            "SELECT MAX(timestamp) FROM namechange_log WHERE user_id = ?",
            (user,),
        )?;
        Ok(last.flatten().unwrap_or(0))
    }

    fn buy_naming(&self, user: i32, price: i32) -> Result<Option<Option<Booked>>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let mut line = None;
        if price > 0 {
            let cost = price.saturating_neg();
            let booking = Booking::grant(user, Currency::CREDITS, cost, "economy.api.credits");
            match book_within(&mut work, &[booking])? {
                Verdict::Done(lines) => line = lines.into_iter().next(),
                Verdict::Refused(_) => return Ok(None),
            }
        }
        work.exec_drop(
            "UPDATE users_settings SET allow_name_change = '1' WHERE user_id = ? LIMIT 1",
            (user,),
        )?;
        work.commit()?;
        Ok(Some(line))
    }
}
