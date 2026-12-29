//! What the livecam asks of the database.

use crate::store::StoreError;

/// The questions about it.
pub trait LivecamRecords {
    /// The rooms it may show, in turn.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn filmed_rooms(&self) -> Result<Vec<i32>, StoreError>;
}
