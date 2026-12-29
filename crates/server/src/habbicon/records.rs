//! What the database is asked about habbicons.

use super::{Album, Change, Deed, Refusal};
use crate::store::StoreError;

/// What the hotel has to be told, and to keep, about the habbicons people have.
pub trait HabbiconRecords {
    /// How somebody stands with every habbicon there is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn habbicons(&self, user: i32) -> Result<Album, StoreError>;

    /// Does what somebody wants done, all of it or nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn change_habbicons(
        &self,
        user: i32,
        deed: Deed,
    ) -> Result<Result<Change, Refusal>, StoreError>;

    /// Gives somebody a habbicon for nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_habbicon(
        &self,
        user: i32,
        habbicon: i32,
    ) -> Result<Result<Change, Refusal>, StoreError>;

    /// Somebody uses a habbicon of theirs. `None` when they do not have it. The time is in thousandths of a second since 1970.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn use_habbicon(&self, user: i32, habbicon: i32, now: i64)
    -> Result<Option<Album>, StoreError>;

    /// Somebody has looked at these, or at all of theirs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn see_habbicons(&self, user: i32, which: Option<&[i32]>) -> Result<(), StoreError>;
}
