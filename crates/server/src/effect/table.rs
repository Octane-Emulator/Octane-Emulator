//! Effects in the table `users_effects`.

use mysql::{PooledConn, TxOpts};
use polaris_persistence::Prepared;

use super::Owned;
use crate::store::StoreError;

type Conn = Prepared<PooledConn>;

/// An effect somebody is to have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gift {
    /// Who.
    pub user: i32,
    /// The effect, by the client's number.
    pub effect: i32,
    /// How many seconds it lasts once it is worn, or zero for good.
    pub lasts: i32,
    /// The piece of furniture it is in, which is gone then.
    pub from: Option<i32>,
    /// When it is, in seconds since 1970.
    pub now: i64,
}

/// What came of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Given {
    /// They have it now.
    New,
    /// They had it before. So many seconds of how many it lasts are left, both zero if it is for good.
    Known {
        /// How many it lasts.
        lasts: i32,
        /// How many are left.
        left: i32,
    },
    /// What it was in is not there, or not theirs.
    Gone,
}

/// Somebody has an effect from now on and wears it, unless they had it. One from a piece of furniture they have from
/// that alone, and what they had stays as it was.
pub(crate) fn give(conn: &mut Conn, gift: &Gift) -> Result<Given, StoreError> {
    let &Gift {
        user,
        effect,
        lasts,
        from,
        now,
    } = gift;
    let mut work = conn.transaction(TxOpts::default())?;
    let had: Option<(i32, i64, i32)> = work.exec_first(
        "SELECT duration, activation_timestamp, total FROM users_effects \
         WHERE user_id = ? AND effect = ? FOR UPDATE",
        (user, effect),
    )?;
    if let Some((lasts, since, total)) = had {
        let is_over = lasts > 0 && since >= 0 && since.saturating_add(i64::from(lasts)) <= now;
        // One that is over makes way for the next of its kind, and there may be none.
        let total = total.saturating_sub(i32::from(is_over));
        if total > 0 {
            let since = if is_over || since < 0 { now } else { since };
            if from.is_none() {
                work.exec_drop(
                    "UPDATE users_effects SET activation_timestamp = ?, total = ? \
                     WHERE user_id = ? AND effect = ?",
                    (since, total, user, effect),
                )?;
            }
            work.commit()?;
            let left = if lasts > 0 {
                let left = since.saturating_add(i64::from(lasts)).saturating_sub(now);
                i32::try_from(left).unwrap_or(lasts)
            } else {
                0
            };
            return Ok(Given::Known {
                lasts: lasts.max(0),
                left,
            });
        }
        work.exec_drop(
            "DELETE FROM users_effects WHERE user_id = ? AND effect = ?",
            (user, effect),
        )?;
    }
    if let Some(item) = from {
        let gone = work
            .exec_iter(
                "DELETE FROM items WHERE id = ? AND user_id = ?",
                (item, user),
            )?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(Given::Gone);
        }
    }
    work.exec_drop(
        "INSERT INTO users_effects (user_id, effect, total, duration, activation_timestamp) \
         VALUES (?, ?, 1, ?, ?)",
        (user, effect, lasts, now),
    )?;
    work.commit()?;
    Ok(Given::New)
}

/// What effects somebody has.
pub(crate) fn of(conn: &mut Conn, user: i32) -> Result<Vec<Owned>, StoreError> {
    let rows: Vec<(i32, i32, i64, i32)> = conn.exec(
        "SELECT effect, duration, activation_timestamp, total FROM users_effects \
         WHERE user_id = ? ORDER BY effect",
        (user,),
    )?;
    let owned = |(effect, lasts, since, total)| Owned {
        effect,
        lasts,
        since,
        total,
    };
    Ok(rows.into_iter().map(owned).collect())
}

/// One of an effect begins to run out, unless one does already.
pub(crate) fn begin(conn: &mut Conn, user: i32, effect: i32, now: i64) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_effects SET activation_timestamp = ? \
         WHERE user_id = ? AND effect = ? AND activation_timestamp < 0",
        (now, user, effect),
    )?)
}

/// The one of an effect that has been going since then is over.
pub(crate) fn end(conn: &mut Conn, user: i32, effect: i32, since: i64) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    work.exec_drop(
        "UPDATE users_effects SET activation_timestamp = -1, total = total - 1 \
         WHERE user_id = ? AND effect = ? AND activation_timestamp = ? AND duration > 0",
        (user, effect, since),
    )?;
    work.exec_drop(
        "DELETE FROM users_effects WHERE user_id = ? AND effect = ? AND total <= 0",
        (user, effect),
    )?;
    Ok(work.commit()?)
}
