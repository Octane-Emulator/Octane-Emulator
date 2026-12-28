//! What the words that are filtered ask of the database.

use crate::store::StoreError;

/// The questions about them.
pub trait WordRecords {
    /// Notes that nobody is to say this word in a room, or that people may.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn ban_word(&self, room: i32, word: &str, is_banned: bool) -> Result<(), StoreError>;

    /// Notes that somebody does not want to read this word, or no longer minds.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn mask_word(&self, user: i32, word: &str, is_masked: bool) -> Result<(), StoreError>;

    /// Notes that staff have picked a room to be seen, or no longer.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn pick_room(&self, room: i32, is_picked: bool) -> Result<(), StoreError>;
}
