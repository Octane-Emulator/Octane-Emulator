//! What is asked of the database about treasure hunts.

use super::{Hunts, Trail};
use crate::pet::Fauna;
use crate::prize::Present;
use crate::shop::Receipt;
use crate::store::StoreError;

/// Somebody clicks a piece that is hidden.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Find {
    /// The hunt.
    pub hunt: i32,
    /// The piece.
    pub item: i32,
    /// How many there are.
    pub pieces: i32,
    /// Who it is, and what there is for them once they have all.
    pub present: Present,
}

/// The questions about them.
pub trait TreasureRecords {
    /// The hunts there are.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn hunts(&self) -> Result<Hunts, StoreError>;

    /// Writes down that somebody has found something, and gives them what there is for it if that was the last. That is
    /// nothing if it was not, or if they have had it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn find_treasure(
        &self,
        find: &Find,
        fauna: &Fauna,
        now: i64,
    ) -> Result<(Trail, Option<Receipt>), StoreError>;
}
