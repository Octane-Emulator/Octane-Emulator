//! Names, in the database.

use mysql::prelude::Queryable;
use mysql::{Transaction, TxOpts};
use octane_persistence::Prepared;

use super::KeptName;
use super::records::NamingRecords;
use crate::purse::table::book_within;
use crate::purse::{Booked, Booking, Currency, Verdict};
use crate::store::{MySqlStore, StoreError, if_there};

/// What the database says when somebody has the name.
const DUPLICATE: u16 = 1062;

/// Whether a name was somebody else's before and is kept for them. Those of an account that is gone are free, and a
/// database that is older than the table for it has none.
pub(crate) fn is_kept(
    conn: &mut Prepared<impl Queryable>,
    name: &str,
    asks: i32,
) -> Result<bool, StoreError> {
    let kept: Option<Option<i32>> = if_there(conn.exec_first(
        "SELECT 1 FROM users_reserved_names kept INNER JOIN users ON users.id = kept.user_id \
         WHERE kept.name = ? AND kept.user_id <> ? LIMIT 1",
        (name, asks),
    ))?;
    Ok(kept.flatten().is_some())
}

/// Keeps the name that somebody has for them, as they take another one.
pub(crate) fn keep_name(
    work: &mut Prepared<Transaction<'_>>,
    user: i32,
    name: &str,
    now: i64,
) -> Result<(), StoreError> {
    if_there(work.exec_drop(
        "INSERT INTO users_reserved_names (user_id, name, reserved_at) VALUES (?, ?, ?) \
         ON DUPLICATE KEY UPDATE user_id = VALUES(user_id), reserved_at = VALUES(reserved_at)",
        (user, name, now),
    ))?;
    Ok(())
}

/// What somebody is called needs no keeping.
pub(crate) fn has_name(
    work: &mut Prepared<Transaction<'_>>,
    user: i32,
    name: &str,
) -> Result<(), StoreError> {
    if_there(work.exec_drop(
        "DELETE FROM users_reserved_names WHERE user_id = ? AND name = ?",
        (user, name),
    ))?;
    Ok(())
}

impl NamingRecords for MySqlStore {
    fn is_called(&self, name: &str, asks: i32) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let found: Option<i32> =
            conn.exec_first("SELECT id FROM users WHERE username = ? LIMIT 1", (name,))?;
        if found.is_some() {
            return Ok(true);
        }
        is_kept(&mut conn, name, asks)
    }

    fn take_name(
        &self,
        user: i32,
        old: &str,
        new: &str,
        now: i64,
        keeps: bool,
    ) -> Result<bool, StoreError> {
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
        if keeps {
            keep_name(&mut work, user, old, now)?;
        }
        has_name(&mut work, user, new)?;
        work.commit()?;
        Ok(true)
    }

    fn kept_names(&self, user: i32) -> Result<Vec<KeptName>, StoreError> {
        let kept = self.conn()?.exec_map(
            "SELECT id, name FROM users_reserved_names WHERE user_id = ? \
             ORDER BY reserved_at DESC, id DESC",
            (user,),
            |(id, name)| KeptName { id, name },
        );
        Ok(if_there(kept)?.unwrap_or_default())
    }

    fn let_go_of_name(&self, user: i32, kept: i32) -> Result<(), StoreError> {
        let gone = self.conn()?.exec_drop(
            "DELETE FROM users_reserved_names WHERE id = ? AND user_id = ?",
            (kept, user),
        );
        if_there(gone)?;
        Ok(())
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
