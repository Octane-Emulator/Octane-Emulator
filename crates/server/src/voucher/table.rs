//! Codes in the database.

use mysql::{Transaction, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::{Redeemed, Redemption, Validity, Voucher};
use crate::pet::Fauna;
use crate::purse::Verdict;
use crate::purse::table::{book_within, hold};
use crate::shop::Outcome;
use crate::shop::till::buy_within;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// What a code stands for, and how it stands for somebody. Capitals matter.
pub(crate) fn find(
    conn: &mut Conn,
    code: &str,
    user: i32,
) -> Result<Option<(Voucher, Validity)>, StoreError> {
    let rows = conn.exec(
        "SELECT id, code, credits, points, points_type, catalog_item_id, amount, `limit` \
         FROM vouchers WHERE code = ? ORDER BY id",
        (code,),
    )?;
    for row in rows {
        let voucher = voucher(&mut Columns(row))?;
        if voucher.code == code {
            let times: Option<(i64, i64)> = conn.exec_first(HANDED_IN, (user, voucher.id))?;
            let (times, by_them) = times.unwrap_or_default();
            let standing = voucher.validity(times, by_them);
            return Ok(Some((voucher, standing)));
        }
    }
    Ok(None)
}

const HANDED_IN: &str =
    "SELECT COUNT(*), COUNT(IF(user_id = ?, 1, NULL)) FROM voucher_history WHERE voucher_id = ?";

fn voucher(row: &mut Columns) -> Result<Voucher, StoreError> {
    Ok(Voucher {
        id: row.get("id")?,
        code: row.get("code")?,
        credits: row.get("credits")?,
        points: row.get("points")?,
        currency: row.get("points_type")?,
        offer: row.get("catalog_item_id")?,
        times: row.get("amount")?,
        times_each: row.get("limit")?,
    })
}

/// Gives somebody all that a code is good for and counts that, or neither. One that is used up goes.
pub(crate) fn redeem(
    conn: &mut Conn,
    redemption: &Redemption,
    fauna: &Fauna,
) -> Result<Redeemed, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let redeemed = redeem_within(&mut work, redemption, fauna)?;
    match redeemed {
        Redeemed::Done { .. } | Redeemed::Not(_) => work.commit()?,
        Redeemed::Refused(_) | Redeemed::TooMuch => work.rollback()?,
    }
    Ok(redeemed)
}

fn redeem_within(
    work: &mut Prepared<Transaction<'_>>,
    redemption: &Redemption,
    fauna: &Fauna,
) -> Result<Redeemed, StoreError> {
    let Redemption { voucher, user, .. } = redemption;
    // Whoever hands in the same code waits for this.
    let is_there: Option<i32> = work.exec_first(
        "SELECT id FROM vouchers WHERE id = ? FOR UPDATE",
        (voucher.id,),
    )?;
    // Before anything else is looked at, for what they get goes by what they have.
    hold(work, *user)?;
    let times: Option<(i64, i64)> = work.exec_first(HANDED_IN, (user, voucher.id))?;
    let (times, by_them) = times.unwrap_or_default();
    match voucher.validity(times, by_them) {
        Validity::Good if is_there.is_some() => {}
        Validity::EnoughForThem => return Ok(Redeemed::Not(Validity::EnoughForThem)),
        _ => {
            // By its number, for the database takes a code that differs only in its capitals for the same.
            work.exec_drop("DELETE FROM vouchers WHERE id = ?", (voucher.id,))?;
            return Ok(Redeemed::Not(Validity::UsedUp));
        }
    }
    work.exec_drop(
        "INSERT INTO voucher_history (voucher_id, user_id, timestamp) VALUES (?, ?, ?)",
        (voucher.id, user, redemption.now),
    )?;
    let receipt = match &redemption.order {
        None => Box::default(),
        Some(order) => match buy_within(work, order, fauna)? {
            Outcome::Done(receipt) => receipt,
            Outcome::Refused(refusal) => return Ok(Redeemed::Refused(refusal)),
        },
    };
    let bookings = voucher.bookings(*user);
    let given = if bookings.is_empty() {
        Vec::new()
    } else {
        let Verdict::Done(lines) = book_within(work, &bookings)? else {
            return Ok(Redeemed::TooMuch);
        };
        bookings
            .iter()
            .zip(lines)
            .map(|(booking, line)| (booking.currency, booking.amount, line))
            .collect()
    };
    Ok(Redeemed::Done { receipt, given })
}
