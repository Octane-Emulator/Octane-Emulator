//! What is asked of the database about people who are new.

use super::{StarterGift, Tour};
use crate::store::StoreError;

/// The questions about them.
pub trait NewcomerRecords {
    /// The gifts that a new user chooses from, in order.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn starter_gifts(&self) -> Result<Vec<StarterGift>, StoreError>;

    /// Writes down that somebody has had their gift, and says whether they had not before.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn claim_starter_gift(&self, user: i32) -> Result<bool, StoreError>;

    /// Writes down that somebody has not had their gift after all, as it could not be made.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn return_starter_gift(&self, user: i32) -> Result<(), StoreError>;

    /// Writes down how far somebody is with the tour.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn toured(&self, user: i32, tour: Tour) -> Result<(), StoreError>;

    /// Whether somebody is still to be asked how they look and where they live. Somebody who `is_new` is from now on,
    /// unless they have a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn has_yet_to_begin(&self, user: i32, is_new: bool) -> Result<bool, StoreError>;

    /// Somebody has been asked that, and wants to live in a room like this one, or in none if it is 0. The number of
    /// theirs, if they have one now that they had not.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn begin(&self, user: i32, name: &str, template: i32) -> Result<Option<i32>, StoreError>;

    /// Where somebody's mail goes, and whether that is known to be theirs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn address_of(&self, user: i32) -> Result<(String, bool), StoreError>;

    /// Has somebody's mail go there from now on, unless somebody else's does, and says whether it will.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_address(&self, user: i32, address: &str) -> Result<bool, StoreError>;
}
