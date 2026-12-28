//! Photos, in the database.

use mysql::{PooledConn, TxOpts};
use polaris_persistence::Prepared;

use super::{Exposure, Purchase};
use crate::furniture;
use crate::purse::table::book_within;
use crate::purse::{Booked, Booking, Verdict};
use crate::shop::Receipt;
use crate::store::StoreError;

type Conn = Prepared<PooledConn>;

const A_DAY: i64 = 86_400;

/// Gives somebody their photo and takes what it costs, or neither. `None` when they cannot pay for it.
pub(crate) fn buy(conn: &mut Conn, purchase: &Purchase) -> Result<Option<Receipt>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let Verdict::Done(lines) = book_within(&mut work, &purchase.price)? else {
        work.rollback()?;
        return Ok(None);
    };
    let item = work
        .exec_iter(
            "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, ?, '0:0')",
            (purchase.user, purchase.article, &purchase.data),
        )?
        .last_insert_id()
        .and_then(|id| i32::try_from(id).ok())
        .unwrap_or_default();
    work.exec_drop(
        "UPDATE items SET extra_data = ? WHERE id = ?",
        (purchase.data.replace("%id%", &item.to_string()), item),
    )?;
    let furniture = furniture::table::one(&mut work, item)?;
    work.commit()?;
    let paid = purchase.price.iter().zip(lines);
    Ok(Some(Receipt {
        furniture: furniture.into_iter().collect(),
        paid: paid
            .map(|(booking, line)| (booking.currency, booking.amount, line))
            .collect(),
        ..Receipt::default()
    }))
}

/// Shows a photo to everybody and takes what that costs, or neither. `None` when whoever took it cannot pay for it.
pub(crate) fn publish(
    conn: &mut Conn,
    photo: &Exposure,
    price: &[Booking],
) -> Result<Option<Vec<Booked>>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let Verdict::Done(lines) = book_within(&mut work, price)? else {
        work.rollback()?;
        return Ok(None);
    };
    work.exec_drop(
        "INSERT INTO camera_web (user_id, room_id, timestamp, url) VALUES (?, ?, ?, ?)",
        (photo.user, photo.room, photo.now, &photo.address),
    )?;
    work.commit()?;
    Ok(Some(lines))
}

/// Enters a photo into the competition, unless this many of theirs have been since yesterday. Says whether it is in it.
pub(crate) fn enter(conn: &mut Conn, photo: &Exposure, most: i32) -> Result<bool, StoreError> {
    let count: Option<i64> = conn.exec_first(
        "SELECT COUNT(*) FROM camera_competition_entries WHERE user_id = ? AND submitted_at > ?",
        (photo.user, photo.now.saturating_sub(A_DAY)),
    )?;
    if count.unwrap_or_default() >= i64::from(most) {
        return Ok(false);
    }
    conn.exec_drop(
        "INSERT INTO camera_competition_entries (user_id, room_id, url, submitted_at) VALUES (?, ?, ?, ?)",
        (photo.user, photo.room, &photo.address, photo.now),
    )?;
    Ok(true)
}
