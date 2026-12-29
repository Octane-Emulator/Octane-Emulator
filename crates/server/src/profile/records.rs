//! What the window about somebody asks of the database.

use super::{Bond, Gallery, Portrait, Setting};
use crate::account::Preferences;
use crate::friend::Whom;
use crate::store::StoreError;

/// The questions about it.
pub trait ProfileRecords {
    /// Everything about somebody, for this user to look at, or `None` when there is no such person.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn person_in_full(&self, whom: &Whom, viewer: i32) -> Result<Option<Portrait>, StoreError>;

    /// Whether somebody hides who they are, and whom they have a feeling for.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn bonds(&self, user: i32) -> Result<(bool, Vec<Bond>), StoreError>;

    /// What there is to pick.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn gallery(&self) -> Result<Gallery, StoreError>;

    /// Writes down what somebody has picked.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_setting(&self, user: i32, setting: Setting) -> Result<(), StoreError>;

    /// Writes down whether somebody has blocked another.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn block(&self, user: i32, other: i32, is_blocked: bool) -> Result<(), StoreError>;

    /// Writes down how somebody likes their client, but for what is kept as it changes by itself.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_preferences(&self, user: i32, likes: &Preferences) -> Result<(), StoreError>;
}
