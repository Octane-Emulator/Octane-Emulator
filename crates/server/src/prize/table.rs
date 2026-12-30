//! Giving somebody what they have earned.

use mysql::{Transaction, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::owed::{MOST_TRIES, Owed, OwedRecords};
use super::{Present, Reward};
use crate::pet::Fauna;
use crate::purse::table::book_within;
use crate::purse::{Booking, Name, Verdict};
use crate::shop::Receipt;
use crate::shop::till::grant_within;
use crate::store::{MySqlStore, StoreError, if_there};

type Work<'a> = Prepared<Transaction<'a>>;

/// Those of these that are not in the books yet.
pub(crate) fn unbooked(
    work: &mut Work<'_>,
    bookings: &[Booking],
) -> Result<Vec<Booking>, StoreError> {
    let mut left = Vec::with_capacity(bookings.len());
    for booking in bookings {
        let is_booked: Option<i32> = match &booking.name {
            Name::Only(name) => work.exec_first(
                "SELECT 1 FROM logs_economy WHERE operation_id = ? LIMIT 1",
                (name,),
            )?,
            Name::New(..) => None,
        };
        if is_booked.is_none() {
            left.push(booking.clone());
        }
    }
    Ok(left)
}

/// Gives somebody all of a present. `None` when they cannot have it. Whoever calls this undoes it all then.
pub(crate) fn give(
    work: &mut Work<'_>,
    present: &Present,
    fauna: &Fauna,
    now: i64,
) -> Result<Option<Receipt>, StoreError> {
    if present.is_missing() {
        return Ok(None);
    }
    let mut receipt = Receipt::default();
    // What was paid already is not paid again.
    let bookings = unbooked(work, present.pay.as_slice())?;
    if !bookings.is_empty() {
        let Verdict::Done(lines) = book_within(work, &bookings)? else {
            return Ok(None);
        };
        let paid = bookings.iter().zip(lines);
        let paid = paid.map(|(booking, line)| (booking.currency, booking.amount, line));
        receipt.paid = paid.collect();
    }
    let is_given = grant_within(
        work,
        present.user,
        &present.goods,
        fauna,
        (&mut receipt, now),
    )?;
    Ok(is_given.then_some(receipt))
}

/// Notes that somebody takes something, with `note`, and gives it to them. When they cannot have it, it waits for them.
/// `None`, and nothing of it, when `note` says that they may not take it, or nothing can wait.
pub(crate) fn hand_out(
    conn: &mut Prepared<PooledConn>,
    present: &Present,
    fauna: &Fauna,
    now: i64,
    note: impl Fn(&mut Work<'_>) -> Result<bool, StoreError>,
) -> Result<Option<Receipt>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    if !note(&mut work)? {
        work.rollback()?;
        return Ok(None);
    }
    if let Some(receipt) = give(&mut work, present, fauna, now)? {
        work.commit()?;
        return Ok(Some(receipt));
    }
    work.rollback()?;
    let Some(owed) = &present.owed else {
        return Ok(None);
    };
    let mut work = conn.transaction(TxOpts::default())?;
    if !note(&mut work)? || !put_by(&mut work, present.user, owed, now)? {
        work.rollback()?;
        return Ok(None);
    }
    work.commit()?;
    tracing::warn!(
        user = present.user,
        reward = owed.name,
        kind = owed.reward.kind,
        which = owed.reward.extra,
        "it cannot be given, and waits until they come in again"
    );
    Ok(Some(Receipt::default()))
}

/// Has something wait for somebody. Says whether the hotel has a place for that.
fn put_by(work: &mut Work<'_>, user: i32, owed: &Owed, now: i64) -> Result<bool, StoreError> {
    let (kind, extra) = (&owed.reward.kind, &owed.reward.extra);
    let put = work.exec_drop(
        "INSERT INTO users_pending_rewards \
             (operation_id, user_id, reward_type, reward_extra, reward_amount, created_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
        (&owed.name, user, kind, extra, owed.reward.amount, now),
    );
    Ok(if_there(put)?.is_some())
}

impl OwedRecords for MySqlStore {
    fn owed(&self, user: i32) -> Result<Vec<Owed>, StoreError> {
        let rows = self.conn()?.exec(
            "SELECT operation_id, reward_type, reward_extra, reward_amount FROM users_pending_rewards \
             WHERE user_id = ? AND attempts < ? ORDER BY created_at, operation_id",
            (user, MOST_TRIES),
        );
        let rows: Vec<(String, String, String, i32)> = if_there(rows)?.unwrap_or_default();
        let owed = |(name, kind, extra, amount): (_, String, String, _)| Owed {
            name,
            reward: Reward {
                kind: kind.trim().to_lowercase(),
                extra: extra.trim().to_owned(),
                amount,
            },
        };
        Ok(rows.into_iter().map(owed).collect())
    }

    fn settle_owed(
        &self,
        name: &str,
        present: Option<&Present>,
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        let mut conn = self.conn()?;
        if let Some(present) = present {
            let mut work = conn.transaction(TxOpts::default())?;
            let gone = work.exec_iter(
                "DELETE FROM users_pending_rewards WHERE operation_id = ?",
                (name,),
            )?;
            let was_there = gone.affected_rows() == 1;
            drop(gone);
            if !was_there {
                // They have it by now.
                work.rollback()?;
                return Ok(Some(Receipt::default()));
            }
            if let Some(receipt) = give(&mut work, present, fauna, now)? {
                work.commit()?;
                return Ok(Some(receipt));
            }
            work.rollback()?;
        }
        conn.exec_drop(
            "UPDATE users_pending_rewards SET attempts = attempts + 1 WHERE operation_id = ?",
            (name,),
        )?;
        Ok(None)
    }
}
