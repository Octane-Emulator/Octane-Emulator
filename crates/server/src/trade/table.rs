//! Furniture that changes hands, in the database.

use mysql::{TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use super::Deal;
use crate::purse::Verdict;
use crate::purse::table::book_within;
use crate::store::StoreError;

/// Does all of a deal, or none of it. It is refused when something in it is not whose it was.
pub(crate) fn trade(conn: &mut Prepared<PooledConn>, deal: &Deal) -> Result<Verdict, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let [one, two] = &deal.parties;
    let log = match deal.logged_at {
        None => 0,
        Some(now) => {
            let count = |gives: &[_]| i32::try_from(gives.len()).unwrap_or(i32::MAX);
            let written = work.exec_iter(
                "INSERT INTO room_trade_log (user_one_id, user_two_id, user_one_ip, user_two_ip, \
                     timestamp, user_one_item_count, user_two_item_count) \
                 VALUES (:one, :two, :from_one, :from_two, :now, :of_one, :of_two)",
                params! {
                    "one" => one.user,
                    "two" => two.user,
                    "from_one" => one.address.to_string(),
                    "from_two" => two.address.to_string(),
                    "now" => now,
                    "of_one" => count(&one.gives),
                    "of_two" => count(&two.gives),
                },
            )?;
            written.last_insert_id().unwrap_or_default()
        }
    };

    for (from, to) in [(one, two), (two, one)] {
        for &(item, credits) in &from.gives {
            if deal.logged_at.is_some() {
                work.exec_drop(
                    "INSERT INTO room_trade_log_items (id, item_id, user_id) VALUES (?, ?, ?)",
                    (log, item, from.user),
                )?;
            }
            let moved = if credits > 0 {
                work.exec_iter(
                    "DELETE FROM items WHERE id = ? AND user_id = ? LIMIT 1",
                    (item, from.user),
                )?
            } else {
                work.exec_iter(
                    "UPDATE items SET user_id = ? WHERE id = ? AND user_id = ? LIMIT 1",
                    (to.user, item, from.user),
                )?
            };
            let count = moved.affected_rows();
            drop(moved);
            if count != 1 {
                work.rollback()?;
                return Ok(Verdict::Refused(0));
            }
        }
    }

    let verdict = book_within(&mut work, &deal.bookings(log))?;
    match verdict {
        Verdict::Done(_) => work.commit()?,
        Verdict::Refused(_) => work.rollback()?,
    }
    Ok(verdict)
}
