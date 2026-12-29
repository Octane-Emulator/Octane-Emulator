//! What the database is asked about chests.

use polaris_game::ItemId;

use super::ledger::{Details, Line, Overview, Query};
use super::{Emptied, Emptying, Enlarging, Filling, Notice, Page, Settlement};
use crate::purse::Verdict;
use crate::store::StoreError;

/// What the hotel has to be told, and to keep, about chests.
pub trait ChestRecords {
    /// Writes down how a chest is set.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_chest(&self, page: &Page) -> Result<(), StoreError>;

    /// Puts what somebody has into a chest, and says which of it went in. Coins go in all or not at all.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn fill_chest(&self, filling: &Filling) -> Result<Vec<i32>, StoreError>;

    /// Gives somebody what is in chests: all of it, or nothing. `None` when any of it is not there any more, or cannot be
    /// booked.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn empty_chests(&self, emptying: &Emptying) -> Result<Option<Emptied>, StoreError>;

    /// Has everything change hands that is to when somebody deals by a contract, and says what has come of each part of it that
    /// comes out of chests. `None` when any of it cannot.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn settle_deal(&self, settlement: &Settlement) -> Result<Option<Vec<Emptied>>, StoreError>;

    /// Whether all of these may trade. `is_earned` says whether they have to have earned that. Whoever there is no word of may.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn may_all_trade(&self, users: &[i32], is_earned: bool, now: i64) -> Result<bool, StoreError>;

    /// Makes a chest larger, and has its owner pay for it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn enlarge_chest(&self, enlarging: &Enlarging) -> Result<Verdict, StoreError>;

    /// Gives back what is in these, which this user has used up. Says who has what now. What is no chest,
    /// or has nothing in it, does not matter.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn release_chests(
        &self,
        user: i32,
        chests: &[ItemId],
    ) -> Result<Vec<(i32, Emptied)>, StoreError>;

    /// Gives back what is in chests that are gone, to whoever had them last.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn clear_lost_chests(&self) -> Result<(), StoreError>;

    /// Writes down what has gone into chests and come out of them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn log_chests(&self, lines: &[Line]) -> Result<(), StoreError>;

    /// A page of what was done with the chests of a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn chest_log(&self, query: &Query) -> Result<Overview, StoreError>;

    /// Everything about one thing that was done with chests of a room, if there is such a one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn chest_details(&self, room: i32, id: i32) -> Result<Option<Details>, StoreError>;

    /// Keeps something for the owner of a chest to be told once they are back.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn leave_notice(&self, owner: i32, notice: &Notice, now: i64) -> Result<(), StoreError>;

    /// What was kept for somebody, the oldest first. It is not kept any longer.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn take_notices(&self, owner: i32) -> Result<Vec<Notice>, StoreError>;
}
