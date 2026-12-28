//! What a website's orders ask of the database.

use super::order::{Respects, Update};
use crate::friend::Asker;
use crate::store::StoreError;

/// The questions about it.
pub trait RconRecords {
    /// Writes down what somebody says about themselves.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_motto(&self, user: i32, motto: &str) -> Result<(), StoreError>;

    /// Writes down until when somebody is muted, whatever it was before. Says whether there is such a user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn mute_until(&self, user: i32, until: i64) -> Result<bool, StoreError>;

    /// Writes down whether somebody may change their name. Says whether there is such a user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn allow_naming(&self, user: i32, is_allowed: bool) -> Result<bool, StoreError>;

    /// Has somebody ask somebody else to be their friend. Gives back who asks, unless they had already.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn ask_to_befriend(&self, asker: i32, user: i32) -> Result<Option<Asker>, StoreError>;

    /// Adds to somebody's respects. Says whether there is such a user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_respects(&self, user: i32, by: Respects) -> Result<bool, StoreError>;

    /// Changes several things about somebody. Says whether there is such a user.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn update_user(&self, user: i32, to: &Update) -> Result<bool, StoreError>;
}
