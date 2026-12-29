//! What rankings ask of the database.

use std::sync::Arc;

use super::Person;
use crate::store::StoreError;

/// Somebody with badges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collector {
    /// Who.
    pub person: Arc<Person>,
    /// How many different ones they have.
    pub badges: i32,
    /// How many of those are of each rarity, the most common first.
    pub by_rarity: [i32; 6],
}

/// Somebody who has achieved something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worthy {
    /// Who.
    pub person: Arc<Person>,
    /// How much.
    pub score: i32,
}

/// The questions about them.
pub trait StandingRecords {
    /// Every badge that anybody has with how many do, the rarest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn owners_of_badges(&self) -> Result<Vec<(String, i32)>, StoreError>;

    /// Everybody who has badges.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn collectors(&self) -> Result<Vec<Collector>, StoreError>;

    /// Everybody who has achieved anything.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn achievers(&self) -> Result<Vec<Worthy>, StoreError>;

    /// Somebody, as they are shown.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn person(&self, user: i32) -> Result<Option<Person>, StoreError>;
}
