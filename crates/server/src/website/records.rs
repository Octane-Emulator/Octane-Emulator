//! What the database holds of it.

use std::collections::HashMap;

use crate::store::StoreError;

/// The question about it.
pub trait WebsiteRecords {
    /// What the owner has set for it, by name: `emulator_api`.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not say.
    fn website_settings(&self) -> Result<HashMap<String, String>, StoreError>;
}
