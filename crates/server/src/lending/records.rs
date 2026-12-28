//! What the hotel keeps of what people have on loan.

use super::{Builder, Loan, Looked};
use crate::furniture::StoredItem;
use crate::store::StoreError;

/// The database, for the builders' club.
pub trait LoanRecords {
    /// How somebody stands with the club, at this time in seconds since 1970.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn builder(&self, user: i32, now: i64) -> Result<Builder, StoreError>;

    /// Who heads a group, if there is such a one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn head_of_guild(&self, guild: i32) -> Result<Option<i32>, StoreError>;

    /// Has somebody have something on loan, that is still to be put down. `None` when it is something that is not
    /// lent.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn lend(&self, loan: &Loan) -> Result<Option<StoredItem>, StoreError>;

    /// Has something on loan be no more, and says who had it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn end_loan(&self, item: i32) -> Result<Option<i32>, StoreError>;

    /// Has what was lent for a room but never came to stand in it be no more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn end_loose_loans(&self, room: i32) -> Result<(), StoreError>;

    /// Hides a room for what is in it, or shows it again. `None` when there is no such room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn look_over(&self, room: i32, now: i64) -> Result<Option<Looked>, StoreError>;

    /// The same for all the rooms of somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn look_over_rooms_of(&self, owner: i32, now: i64) -> Result<Vec<Looked>, StoreError>;

    /// Whether there is anything on loan in the rooms of somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn has_loans_in_rooms_of(&self, owner: i32) -> Result<bool, StoreError>;

    /// Notes that somebody's time in the club is over.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn leave_builders(&self, user: i32, now: i64) -> Result<(), StoreError>;
}
