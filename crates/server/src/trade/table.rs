//! Furniture that changes hands, in the database.

use mysql::{Transaction, TxOpts, Value, params};
use octane_persistence::{PooledConn, Prepared};

use super::Deal;
use crate::purse::Verdict;
use crate::purse::table::book_within;
use crate::store::StoreError;

/// How many things the database is asked about in one go.
const AT_ONCE: usize = 500;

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
        for gives in from.gives.chunks(AT_ONCE) {
            if deal.logged_at.is_some() {
                let lines = vec!["(?, ?, ?)"; gives.len()].join(", ");
                let with = gives.iter().flat_map(|&(item, _)| -> [Value; 3] {
                    [log.into(), item.into(), from.user.into()]
                });
                work.exec_drop(
                    format!(
                        "INSERT INTO room_trade_log_items (id, item_id, user_id) VALUES {lines}"
                    ),
                    with.collect::<Vec<_>>(),
                )?;
            }
            let (money, goods): (Vec<_>, Vec<_>) = gives.iter().partition(|(_, much)| *much > 0);
            let is_all_theirs = moved(&mut work, "DELETE FROM items", None, from.user, &money)?
                && moved(
                    &mut work,
                    "UPDATE items SET user_id = ?",
                    Some(to.user),
                    from.user,
                    &goods,
                )?;
            if !is_all_theirs {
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

/// Does this with all of these things of somebody. Says whether all of them were theirs.
fn moved(
    work: &mut Prepared<Transaction<'_>>,
    what: &str,
    to: Option<i32>,
    from: i32,
    gives: &[(i32, i32)],
) -> Result<bool, StoreError> {
    if gives.is_empty() {
        return Ok(true);
    }
    let marks = vec!["?"; gives.len()].join(", ");
    let with = to
        .into_iter()
        .chain([from])
        .chain(gives.iter().map(|(item, _)| *item));
    let done = work.exec_iter(
        format!("{what} WHERE user_id = ? AND id IN ({marks})"),
        with.collect::<Vec<_>>(),
    )?;
    Ok(usize::try_from(done.affected_rows()) == Ok(gives.len()))
}
