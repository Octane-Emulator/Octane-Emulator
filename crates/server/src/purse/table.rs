//! The books: what everybody has, and every change to it.

use mysql::{Transaction, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::{Booked, Booking, Currency, Name, Purse, Verdict};
use crate::store::StoreError;

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// How much of what there is to say about a booking is kept.
const NOTE_LENGTH: usize = 255;

/// What somebody has, whose credits are known already.
pub(crate) fn purse(conn: &mut Conn, user: i32, credits: i32) -> Result<Purse, StoreError> {
    let others: Vec<(i32, i32)> = conn.exec(
        "SELECT type, amount FROM users_currency WHERE user_id = ?",
        (user,),
    )?;
    let others = others
        .into_iter()
        .map(|(number, amount)| (Currency::new(number), amount));
    Ok(Purse::new(
        others
            .chain([(Currency::CREDITS, credits)])
            .collect::<Vec<_>>(),
    ))
}

/// Does all of these, or none of them.
pub(crate) fn book(conn: &mut Conn, bookings: &[Booking]) -> Result<Verdict, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let verdict = book_within(&mut work, bookings)?;
    finish(work, verdict)
}

/// Keeps what was done, unless something was refused.
fn finish(work: Work<'_>, verdict: Verdict) -> Result<Verdict, StoreError> {
    match verdict {
        Verdict::Done(_) => work.commit()?,
        Verdict::Refused(_) => work.rollback()?,
    }
    Ok(verdict)
}

/// Takes a piece of furniture from whoever has it, and gives them this for it. Refused as well when
/// it is not theirs to give up.
pub(crate) fn exchange(
    conn: &mut Conn,
    item: i32,
    booking: &Booking,
) -> Result<Verdict, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let taken = work
        .exec_iter(
            "DELETE FROM items WHERE id = ? AND user_id = ? \
             AND NOT EXISTS (SELECT 1 FROM builders_club_items b WHERE b.item_id = items.id)",
            (item, booking.user),
        )?
        .affected_rows();
    let verdict = if taken == 1 {
        book_within(&mut work, std::slice::from_ref(booking))?
    } else {
        Verdict::Refused(0)
    };
    finish(work, verdict)
}

/// Whether there is such a user, with whom nobody else does anything until this is done.
///
/// This comes before any plain look at a table. Unless a hotel has it that transactions see whatever others are through with,
/// the first such look settles how one sees all tables from then on, and what somebody else has done while this waited is not
/// seen.
pub(crate) fn hold(work: &mut Work<'_>, user: i32) -> Result<bool, StoreError> {
    let who: Option<i32> =
        work.exec_first("SELECT id FROM users WHERE id = ? FOR UPDATE", (user,))?;
    Ok(who.is_some())
}

/// The same as [`book`] with whatever else is to be done together. Whoever calls this undoes it all
/// when something is refused.
pub(crate) fn book_within(
    work: &mut Work<'_>,
    bookings: &[Booking],
) -> Result<Verdict, StoreError> {
    let unique: Option<String> = work.exec_first("SELECT UUID()", ())?;
    let unique = unique.unwrap_or_default();
    // Two who pay each other at the same moment would wait for each other for ever.
    let mut users: Vec<i32> = bookings.iter().map(|booking| booking.user).collect();
    users.sort_unstable();
    users.dedup();
    for user in users {
        let _: Option<i32> =
            work.exec_first("SELECT credits FROM users WHERE id = ? FOR UPDATE", (user,))?;
    }

    let mut lines = Vec::with_capacity(bookings.len());
    for (index, booking) in bookings.iter().enumerate() {
        let name = match &booking.name {
            Name::New(before, after) => format!("{before}:{unique}{after}"),
            Name::Only(name) => name.clone(),
        };
        let Some(before) = balance(work, booking)? else {
            return Ok(Verdict::Refused(index));
        };
        let Some(after) = booking.applied_to(before) else {
            return Ok(Verdict::Refused(index));
        };
        keep(work, booking, after)?;
        let note: String = booking.note.chars().take(NOTE_LENGTH).collect();
        let line = work
            .exec_iter(
                "INSERT INTO logs_economy (operation_id, user_id, actor_id, operation, reason, \
                     currency_type, amount, balance_before, balance_after, item_id, context) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                (
                    name,
                    booking.user,
                    booking.by,
                    booking.what,
                    &booking.reason,
                    booking.currency.get(),
                    booking.amount,
                    before,
                    after,
                    booking.item,
                    note,
                ),
            )?
            .last_insert_id();
        lines.push(Booked {
            after,
            line: line.unwrap_or_default(),
        });
    }
    Ok(Verdict::Done(lines))
}

/// What somebody has, which nobody else changes until this is done. `None` when there is no such user.
fn balance(work: &mut Work<'_>, booking: &Booking) -> Result<Option<i32>, StoreError> {
    let credits: Option<i32> = work.exec_first(
        "SELECT credits FROM users WHERE id = ? FOR UPDATE",
        (booking.user,),
    )?;
    let Some(credits) = credits else {
        return Ok(None);
    };
    if booking.currency == Currency::CREDITS {
        return Ok(Some(credits));
    }
    let amount: Option<i32> = work.exec_first(
        "SELECT amount FROM users_currency WHERE user_id = ? AND type = ? FOR UPDATE",
        (booking.user, booking.currency.get()),
    )?;
    Ok(Some(amount.unwrap_or(0)))
}

/// Writes down what somebody has now.
fn keep(work: &mut Work<'_>, booking: &Booking, amount: i32) -> Result<(), StoreError> {
    if booking.currency == Currency::CREDITS {
        work.exec_drop(
            "UPDATE users SET credits = ? WHERE id = ?",
            (amount, booking.user),
        )?;
    } else {
        work.exec_drop(
            "INSERT INTO users_currency (user_id, type, amount) VALUES (?, ?, ?) \
             ON DUPLICATE KEY UPDATE amount = VALUES(amount)",
            (booking.user, booking.currency.get(), amount),
        )?;
    }
    Ok(())
}
