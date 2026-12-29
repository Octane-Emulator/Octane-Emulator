//! What the hotel keeps of it.

use super::{Guard, Summary, Trigger};
use crate::store::StoreError;

/// The database, for raids.
pub trait RaidRecords {
    /// How a room is protected, and when it was last raided.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn guard_of(&self, room: i32) -> Result<(Guard, i32), StoreError>;

    /// Notes how a room is protected from now on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn protect(&self, room: i32, guard: &Guard, now: i64) -> Result<(), StoreError>;

    /// Notes that a raid has begun, and gives it a number.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn raid_begins(
        &self,
        room: i32,
        guard: &Guard,
        by: Trigger,
        now: i64,
    ) -> Result<i32, StoreError>;

    /// Notes what a raid was.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn raid_ends(&self, raid: i32, summary: &Summary) -> Result<(), StoreError>;
}
