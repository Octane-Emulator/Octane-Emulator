//! What is asked of the database about habbicons.

use super::{Album, Change, Deed, Refusal};
use crate::store::StoreError;

/// The questions about them.
pub trait HabbiconRecords {
    /// All of them, as somebody sees them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn album(&self, user: i32) -> Result<Album, StoreError>;

    /// Has somebody do something with one, or with a collection, and pay for it if that costs anything.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn collect_icon(
        &self,
        user: i32,
        deed: Deed,
        id: i32,
    ) -> Result<Result<Change, Refusal>, StoreError>;

    /// Gives somebody one for nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn give_icon(&self, user: i32, id: i32) -> Result<Result<Change, Refusal>, StoreError>;

    /// Writes down that somebody uses one, at this time in milliseconds. All of them as they are after it, or `None`
    /// when it is not theirs to use.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn use_icon(&self, user: i32, id: i32, millis: i64) -> Result<Option<Album>, StoreError>;

    /// Writes down that somebody has seen these, or all of them if none is named.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn have_seen_icons(&self, user: i32, ids: &[i32]) -> Result<(), StoreError>;
}
