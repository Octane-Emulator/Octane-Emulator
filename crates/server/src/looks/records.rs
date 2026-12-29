//! What looks ask of the database.

use polaris_game::room::profile::Gender;

use super::Look;
use crate::store::StoreError;

/// The questions about them.
pub trait LooksRecords {
    /// Keeps what somebody looks like.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn wear_look(&self, user: i32, figure: &str, gender: Gender) -> Result<(), StoreError>;

    /// The looks in somebody's wardrobe, by their places.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn looks_kept(&self, user: i32) -> Result<Vec<Look>, StoreError>;

    /// Puts a look into somebody's wardrobe, in place of what was there.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_look(&self, user: i32, look: &Look) -> Result<(), StoreError>;
}
