//! What dressing up a name asks of the database.

use super::rules::Cost;
use super::{Finery, Offers, Prefix};
use crate::purse::Booked;
use crate::store::StoreError;

/// Something for a name, which somebody comes to have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Adornment {
    /// This text.
    Prefix(Prefix),
    /// The icon of this name.
    Icon(String),
}

/// What somebody wears of what they have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wearing {
    /// This text, or 0 for none.
    Prefix(i32),
    /// This icon, or 0 for none.
    Icon(i32),
    /// Everything in this order.
    Order(String),
}

/// The questions about it.
pub trait FineryRecords {
    /// All that somebody has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn finery(&self, user: i32) -> Result<Finery, StoreError>;

    /// All that is for sale.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn finery_offers(&self) -> Result<Offers, StoreError>;

    /// Whether an icon is for sale, or `None` when there is none of that name.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn icon_for_sale(&self, key: &str) -> Result<Option<bool>, StoreError>;

    /// Has somebody wear something they have.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn wear_finery(&self, user: i32, what: &Wearing) -> Result<(), StoreError>;

    /// Takes a text from somebody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn drop_prefix(&self, user: i32, prefix: i32) -> Result<(), StoreError>;

    /// Has somebody pay for something and have it: its number, and what the books say of each of the costs. `None` when
    /// they do not have that much, and then they have nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, and nothing is paid.
    fn buy_finery(
        &self,
        user: i32,
        what: &Adornment,
        costs: &[Cost],
    ) -> Result<Option<(i32, Vec<Booked>)>, StoreError>;
}
