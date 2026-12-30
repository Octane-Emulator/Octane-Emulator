//! The wheel in `wheel_prizes`, who can spin it how often in `wheel_user_state`, and who has won in `wheel_recent_wins`.

use mysql::{Row, Transaction, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::{Balance, Gift, MOST_SPINS, Slice, Spin, WINNERS, Wheel, Winner};
use crate::pet::Fauna;
use crate::purse::table::book_within;
use crate::purse::{Booked, Booking, Verdict};
use crate::shop::Receipt;
use crate::shop::till::grant_within;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

fn slice(row: Row) -> Result<Slice, StoreError> {
    let mut row = Columns(row);
    Ok(Slice {
        id: row.get("id")?,
        kind: row.get("type")?,
        value: row.get("value")?,
        amount: row.get("amount")?,
        currency: row.get("points_type")?,
        weight: row.get("weight")?,
        label: row.get("label")?,
    })
}

const ON_IT: &str = "SELECT id, type, value, amount, points_type, weight, label FROM wheel_prizes \
                     WHERE enabled = 1 ORDER BY sort_order, id";

/// The wheel as it is.
pub(crate) fn wheel(conn: &mut Conn) -> Result<Wheel, StoreError> {
    let slices: Vec<Row> = conn.exec(ON_IT, ())?;
    let winners: Vec<(String, String, String)> = conn.exec(
        "SELECT username, look, prize_label FROM wheel_recent_wins ORDER BY id DESC LIMIT ?",
        (WINNERS,),
    )?;
    let winner = |(name, figure, label)| Winner {
        name,
        figure,
        label,
    };
    Ok(Wheel {
        slices: slices.into_iter().map(slice).collect::<Result<_, _>>()?,
        winners: winners.into_iter().map(winner).collect(),
    })
}

/// How often somebody can spin on this day, which nobody else changes until the work is done. On a new day they have
/// `free` times for nothing again, however many were left.
fn balance_within(
    work: &mut Work<'_>,
    user: i32,
    day: i32,
    free: i32,
) -> Result<Balance, StoreError> {
    // Looking for a row that is not there would have others wait who come here for the first time as well.
    work.exec_drop(
        "INSERT IGNORE INTO wheel_user_state (user_id, free_spins, extra_spins, last_reset) \
         VALUES (?, ?, 0, ?)",
        (user, free, day),
    )?;
    let row: Option<(i32, i32, i32)> = work.exec_first(
        "SELECT free_spins, extra_spins, last_reset FROM wheel_user_state WHERE user_id = ? FOR UPDATE",
        (user,),
    )?;
    let (left, extra, since) = row.unwrap_or_default();
    if since == day {
        return Ok(Balance { free: left, extra });
    }
    let balance = Balance { free, extra };
    work.exec_drop(
        "UPDATE wheel_user_state SET free_spins = ?, last_reset = ? WHERE user_id = ?",
        (free, day, user),
    )?;
    Ok(balance)
}

fn keep(work: &mut Work<'_>, user: i32, balance: Balance) -> Result<(), StoreError> {
    Ok(work.exec_drop(
        "UPDATE wheel_user_state SET free_spins = ?, extra_spins = ? WHERE user_id = ?",
        (balance.free, balance.extra, user),
    )?)
}

/// How often somebody can spin on this day.
pub(crate) fn balance(
    conn: &mut Conn,
    user: i32,
    day: i32,
    free: i32,
) -> Result<Balance, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let balance = balance_within(&mut work, user, day, free)?;
    work.commit()?;
    Ok(balance)
}

/// Takes one of the times somebody can spin, those for nothing first, and gives them what they get for it. `None` when they
/// have none left.
pub(crate) fn spin(conn: &mut Conn, spin: &Spin) -> Result<(Balance, Option<Receipt>), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut balance = balance_within(&mut work, spin.user, spin.day, spin.free)?;
    let from = if balance.free > 0 {
        &mut balance.free
    } else {
        &mut balance.extra
    };
    if *from <= 0 {
        work.commit()?;
        return Ok((balance, None));
    }
    *from = from.saturating_sub(1);
    let mut receipt = Receipt::default();
    match &spin.gift {
        Gift::Spins(more) => {
            let room = MOST_SPINS.saturating_sub(balance.extra).max(0);
            balance.extra = balance.extra.saturating_add(room.min(*more));
        }
        Gift::Present(present) => {
            // Somebody who cannot have more money has spun for nothing.
            if let Some(pay) = &present.pay
                && let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(pay))?
            {
                let lines = lines.into_iter();
                receipt.paid = lines.map(|line| (pay.currency, pay.amount, line)).collect();
            }
            let to = (&mut receipt, spin.now);
            // There are no pets on the wheel.
            let fauna = &Fauna::default();
            if !grant_within(&mut work, spin.user, &present.goods, fauna, to)? {
                work.rollback()?;
                return Ok((self::balance(conn, spin.user, spin.day, spin.free)?, None));
            }
        }
    }
    keep(&mut work, spin.user, balance)?;
    work.commit()?;
    Ok((balance, Some(receipt)))
}

/// Writes down that somebody has won, and forgets those before the last fifty.
pub(crate) fn note_winner(
    conn: &mut Conn,
    user: i32,
    winner: &Winner,
    now: i64,
) -> Result<(), StoreError> {
    conn.exec_drop(
        "INSERT INTO wheel_recent_wins (user_id, username, look, prize_label, won_at) \
         VALUES (?, ?, ?, ?, ?)",
        (user, &winner.name, &winner.figure, &winner.label, now),
    )?;
    let oldest: Option<i32> = conn.exec_first(
        "SELECT id FROM wheel_recent_wins ORDER BY id DESC LIMIT 1 OFFSET ?",
        (WINNERS.saturating_sub(1),),
    )?;
    if let Some(oldest) = oldest {
        conn.exec_drop("DELETE FROM wheel_recent_wins WHERE id < ?", (oldest,))?;
    }
    Ok(())
}

/// Somebody pays to spin once more. `None` when they cannot, or can keep no more.
pub(crate) fn buy(
    conn: &mut Conn,
    booking: &Booking,
    day: i32,
    free: i32,
) -> Result<(Balance, Option<Booked>), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut balance = balance_within(&mut work, booking.user, day, free)?;
    let mut paid = None;
    if balance.extra < MOST_SPINS
        && let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(booking))?
    {
        paid = lines.first().copied();
        balance.extra = balance.extra.saturating_add(1);
        keep(&mut work, booking.user, balance)?;
    }
    work.commit()?;
    Ok((balance, paid))
}

/// Puts these on the wheel in this order, and takes the others off it. What is taken off stays in the table.
pub(crate) fn put(conn: &mut Conn, slices: &[Slice]) -> Result<Vec<Slice>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    work.exec_drop("UPDATE wheel_prizes SET enabled = 0 WHERE enabled = 1", ())?;
    for (place, slice) in (0_i32..).zip(slices) {
        let what = (
            &slice.kind,
            &slice.value,
            slice.amount,
            slice.currency,
            slice.weight,
            &slice.label,
            place,
        );
        if slice.id > 0 {
            let (kind, value, amount, currency, weight, label, place) = what;
            work.exec_drop(
                "UPDATE wheel_prizes SET type = ?, value = ?, amount = ?, points_type = ?, weight = ?, label = ?, \
                     sort_order = ?, enabled = 1 WHERE id = ?",
                (kind, value, amount, currency, weight, label, place, slice.id),
            )?;
        } else {
            work.exec_drop(
                "INSERT INTO wheel_prizes (type, value, amount, points_type, weight, label, sort_order, enabled) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, 1)",
                what,
            )?;
        }
    }
    let slices: Vec<Row> = work.exec(ON_IT, ())?;
    work.commit()?;
    slices.into_iter().map(slice).collect()
}
