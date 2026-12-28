//! What is asked of the database about names.

use crate::purse::Booked;
use crate::store::StoreError;

/// The questions about them.
pub trait NamingRecords {
    /// Whether anybody is called this.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_called(&self, name: &str) -> Result<bool, StoreError>;

    /// Has somebody be called this, if nobody is, and says whether they are.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_name(&self, user: i32, old: &str, new: &str, now: i64) -> Result<bool, StoreError>;

    /// When somebody last took another name, in seconds since 1970, or 0.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn last_naming(&self, user: i32) -> Result<i64, StoreError>;

    /// Has somebody pay to be allowed another name. The books' line of it if anything was paid, or `None` when they do
    /// not have that much.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, and nothing is paid.
    fn buy_naming(&self, user: i32, price: i32) -> Result<Option<Option<Booked>>, StoreError>;
}
