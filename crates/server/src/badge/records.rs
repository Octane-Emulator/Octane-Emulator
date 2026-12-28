//! What the database is asked about badges.

use super::{Badge, Owners};
use crate::shop::NewBadge;
use crate::store::StoreError;

/// What the hotel has to be told, and to keep, about the badges people have.
pub trait BadgeRecords {
    /// The badges somebody has, by their numbers.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn badges_of(&self, user: i32) -> Result<Vec<Badge>, StoreError>;

    /// The badges somebody wears, by where they do.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn badges_worn_by(&self, user: i32) -> Result<Vec<Badge>, StoreError>;

    /// Writes down where somebody wears these.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn wear_badges(&self, user: i32, badges: &[Badge]) -> Result<(), StoreError>;

    /// How many people have each badge.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn badge_owners(&self) -> Result<Owners, StoreError>;

    /// Gives somebody a badge. `None` is when they have it, or when there can be none like that.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn award_badge(&self, user: i32, code: &str) -> Result<Option<NewBadge>, StoreError>;

    /// Takes a badge from somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_badge(&self, user: i32, code: &str) -> Result<(), StoreError>;
}
