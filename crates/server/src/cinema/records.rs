//! What the hotel keeps of it.

use crate::store::StoreError;

/// The database, for watching videos together.
pub trait CinemaRecords {
    /// Videos may be put on in a room from now on, or not.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn open_cinema(&self, room: i32, is_open: bool) -> Result<(), StoreError>;
}
