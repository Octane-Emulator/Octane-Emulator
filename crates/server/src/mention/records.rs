//! What naming people asks of the database.

use super::Mention;
use crate::store::StoreError;

/// Somebody names people, and what is to be kept of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// What each of them is to find, whose number and picture do not matter here.
    pub mention: Mention,
    /// Those of them who are in the hotel.
    pub present: Vec<i32>,
    /// The names of those who are not.
    pub absent: Vec<String>,
    /// How many may be told at most.
    pub most: usize,
    /// Whether somebody who has blocked them is not told.
    pub minds_blocks: bool,
}

/// The questions about it.
pub trait MentionRecords {
    /// Writes down who is named, and finds those who are not in the hotel. Says under which number for whom.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn name_people(&self, told: &Told) -> Result<Vec<(i32, i32)>, StoreError>;

    /// The last to have named somebody, or those before this one, up to so many and one more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn mentions(&self, user: i32, before: i32, count: i32) -> Result<Vec<Mention>, StoreError>;

    /// Throws away what somebody has read of before this second.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot do it.
    fn clear_mentions(&self, user: i32, before: i64) -> Result<(), StoreError>;

    /// Somebody has read one, or all of them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot do it.
    fn read_mentions(&self, user: i32, which: Option<i32>) -> Result<(), StoreError>;

    /// Throws one away.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot do it.
    fn drop_mention(&self, user: i32, which: i32) -> Result<(), StoreError>;

    /// Writes down whether somebody is told when they are named, and when they are one of many.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot do it.
    fn hear_mentions(&self, user: i32, names: bool, crowds: bool) -> Result<(), StoreError>;
}
