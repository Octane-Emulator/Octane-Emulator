//! Giving somebody what they have earned.

use mysql::Transaction;
use polaris_persistence::Prepared;

use super::Present;
use crate::pet::Fauna;
use crate::purse::table::book_within;
use crate::purse::{Booking, Name, Verdict};
use crate::shop::Receipt;
use crate::shop::till::grant_within;
use crate::store::StoreError;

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
