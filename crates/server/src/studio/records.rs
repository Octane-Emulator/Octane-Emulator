//! What the studio asks of the database.

use super::{Actor, Done, Job};
use crate::store::StoreError;

/// The database, for the studio.
pub trait StudioRecords {
    /// Changes the shop, or says what it is. A change that does not come off leaves everything as it was, and is
    /// an answer like any other.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot be reached.
    fn see_to_shop(&self, actor: &Actor, job: &Job) -> Result<Done, StoreError>;
}
