//! What the hotel keeps of guides.

use super::Past;
use crate::store::StoreError;

/// The database, for guides.
pub trait GuideRecords {
    /// Writes down a session that is over.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn remember_guiding(&self, past: &Past) -> Result<(), StoreError>;
}
