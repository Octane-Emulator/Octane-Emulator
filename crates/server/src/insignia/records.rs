//! What badges ask of the database.

use super::{Insignia, Outcome};
use crate::achievement::Worn;
use crate::store::StoreError;

/// The questions about them.
pub trait InsigniaRecords {
    /// All the badges somebody has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn insignia(&self, user: i32) -> Result<Vec<Insignia>, StoreError>;

    /// The badges somebody wears, by their places.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn insignia_worn(&self, user: i32) -> Result<Vec<Worn>, StoreError>;

    /// Has somebody wear these of their badges at these places, and no other.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, and they wear what they did.
    fn wear_insignia(&self, user: i32, choice: &[(i32, String)]) -> Result<Outcome, StoreError>;

    /// The number a badge has as somebody's own, or 0, and how many people have it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn insignia_of(&self, user: i32, code: &str) -> Result<(i32, i32), StoreError>;

    /// Everybody who has a badge, those with the most different ones first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn most_decorated(&self) -> Result<Vec<i32>, StoreError>;

    /// Takes these badges from somebody, who has a rank that they do not belong to.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn strip_insignia(&self, user: i32, codes: &[String]) -> Result<(), StoreError>;
}
