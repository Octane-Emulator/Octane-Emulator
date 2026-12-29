//! What the database is asked about what boxes give people.

use polaris_game::ItemId;

use super::{Draw, Drawn};
use crate::pet::Fauna;
use crate::store::StoreError;

/// What the hotel has to be told, and to keep, about that.
pub trait PrizeRecords {
    /// Gives somebody what they win, if they win anything, and writes down that they have.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn draw_prize(&self, draw: &Draw, fauna: &Fauna) -> Result<Drawn, StoreError>;

    /// Forgets who has won what out of a box.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn forget_prizes(&self, item: ItemId) -> Result<(), StoreError>;

    /// Somebody has got more respect.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_respect(&self, user: i32, amount: i32) -> Result<(), StoreError>;

    /// Somebody has got more points for the best people of the hotel, of which there are never too many to count.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn add_fame(&self, user: i32, amount: i32) -> Result<(), StoreError>;
}
