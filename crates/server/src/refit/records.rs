//! What the furniture editor asks of the database.

use super::{Change, Dossier, Note, Piece, Removal, Search};
use crate::store::StoreError;

/// The database, for the furniture editor.
pub trait RefitRecords {
    /// The pieces on a page of what was found, and how many there are in all.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn search_furniture(&self, search: &Search) -> Result<(Vec<Piece>, i32), StoreError>;

    /// The number of a piece with this number for the client.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn piece_with_sprite(&self, sprite: i32) -> Result<Option<i32>, StoreError>;

    /// What a piece is called.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn classname(&self, piece: i32) -> Result<Option<String>, StoreError>;

    /// Everything about a piece.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn piece_dossier(&self, piece: i32) -> Result<Option<Dossier>, StoreError>;

    /// Changes a piece. Whether there is one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn refit_piece(&self, piece: i32, changes: &[Change]) -> Result<bool, StoreError>;

    /// Is rid of a piece, unless anybody has it or it is sold.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when that cannot be done.
    fn remove_piece(&self, piece: i32) -> Result<Removal, StoreError>;

    /// Gives a piece the name that people call it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn entitle_piece(&self, piece: i32, title: &str) -> Result<(), StoreError>;

    /// Writes down what somebody did with the files.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not written down.
    fn note_refit(&self, note: &Note) -> Result<(), StoreError>;

    /// When somebody last added a piece to the files, in seconds since 1970.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn piece_added_at(&self, classname: &str) -> Result<Option<i64>, StoreError>;

    /// Lists clothing that is not listed yet, or without sets. How much that was.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it cannot be listed.
    fn list_clothing(&self, found: &[(String, String)]) -> Result<usize, StoreError>;
}
