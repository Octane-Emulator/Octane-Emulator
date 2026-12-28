//! What respect asks of the database.

use super::{Allowance, Refilled, Replenished};
use crate::purse::Booking;
use crate::store::StoreError;

/// The questions about it.
pub trait RespectRecords {
    /// Has everybody have their day's worth again, if the last time is more than so many seconds ago or never was.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn refill(&self, daily: Allowance, every: i64, now: i64) -> Result<Refilled, StoreError>;

    /// Has somebody have so many respects to give again, once less than they could, and takes what it costs. `None`, and
    /// nothing is done, when they cannot pay for it or have done it often enough.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn replenish(
        &self,
        user: i32,
        to: i32,
        price: Option<&Booking>,
    ) -> Result<Option<Replenished>, StoreError>;

    /// What somebody says of themselves, as it is kept.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn own_tags(&self, user: i32) -> Result<Option<String>, StoreError>;
}
