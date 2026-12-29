//! What the hotel keeps of it.

use super::{Candidate, Contest};
use crate::store::StoreError;

/// The database, for competitions between rooms.
pub trait ContestRecords {
    /// The competition that runs at some moment, or would but for a pause between entering and voting.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn contest(&self, now: i64) -> Result<Option<Contest>, StoreError>;

    /// What counts of a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn candidate(&self, room: i32) -> Result<Option<Candidate>, StoreError>;

    /// The rooms of somebody, the last one first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn own_rooms(&self, user: i32) -> Result<Vec<i32>, StoreError>;

    /// The room somebody has entered.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn room_entered(&self, contest: i32, user: i32) -> Result<Option<i32>, StoreError>;

    /// By which number a room is in it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn entry(&self, contest: i32, room: i32) -> Result<Option<i32>, StoreError>;

    /// Enters a room. Says whether it is, for a room is in once and somebody has one room in it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn enter_contest(
        &self,
        contest: i32,
        room: i32,
        user: i32,
        now: i64,
    ) -> Result<bool, StoreError>;

    /// How often somebody has voted after some moment.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn votes_since(&self, contest: i32, user: i32, since: i64) -> Result<i32, StoreError>;

    /// Whether somebody has voted for a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn has_voted(&self, contest: i32, entry: i32, user: i32) -> Result<bool, StoreError>;

    /// Somebody votes for a room, unless they have. Says whether it counts.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn vote_for_room(
        &self,
        contest: i32,
        entry: i32,
        user: i32,
        now: i64,
    ) -> Result<bool, StoreError>;

    /// Any room that is in it but this one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn any_entered(&self, contest: i32, but: i32) -> Result<Option<i32>, StoreError>;

    /// A page of the rooms in it, those with the most votes first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn entered_rooms(&self, contest: i32, page: i32, size: i32) -> Result<Vec<i32>, StoreError>;

    /// How many rooms are in it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn count_entries(&self, contest: i32) -> Result<i32, StoreError>;
}
