//! What pictures on profiles ask of the database.

use std::collections::HashSet;

use super::Kind;
use crate::store::StoreError;

/// A picture somebody has put up at some time and still has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Likeness {
    /// Its number.
    pub id: i32,
    /// Whose it is.
    pub user: i32,
    /// Where it goes.
    pub kind: Kind,
    /// Its file.
    pub file: String,
    /// When it was put up, in seconds since 1970.
    pub made: i32,
}

/// What somebody shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shown {
    /// The files of their banner and of their background. What they have not is empty.
    pub files: [String; 2],
    /// Whether they may put none up.
    pub is_barred: bool,
}

impl Shown {
    /// The file of this kind.
    #[must_use]
    pub fn of(&self, kind: Kind) -> &str {
        let [banner, background] = &self.files;
        match kind {
            Kind::Banner => banner,
            Kind::Background => background,
        }
    }
}

/// The questions about them.
pub trait LikenessRecords {
    /// What somebody shows now.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn shown_likeness(&self, user: i32) -> Result<Shown, StoreError>;

    /// Has somebody show this file, or none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn show_likeness(&self, user: i32, kind: Kind, file: Option<&str>) -> Result<(), StoreError>;

    /// Keeps a new one and has them show it. Its number is not looked at.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_up_likeness(&self, likeness: &Likeness) -> Result<(), StoreError>;

    /// Those of a kind that somebody has, the newest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn likenesses(&self, user: i32, kind: Kind) -> Result<Vec<Likeness>, StoreError>;

    /// The one with this number, if it is still there.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn likeness(&self, id: i32) -> Result<Option<Likeness>, StoreError>;

    /// Notes that a file is no more, by whom and since when.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn drop_likeness(&self, file: &str, by: i32, at: i32) -> Result<(), StoreError>;

    /// Has somebody not put any up any more, or lets them again.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn bar_likeness(&self, user: i32, is_barred: bool) -> Result<(), StoreError>;

    /// Has somebody show a background they have mixed, or none.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_mixture(&self, user: i32, written: &str) -> Result<(), StoreError>;

    /// Every file that anybody shows or has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn likeness_files(&self) -> Result<HashSet<String>, StoreError>;
}
