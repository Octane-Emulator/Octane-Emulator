//! What is asked of the database about names.

use super::KeptName;
use crate::purse::Booked;
use crate::store::StoreError;

/// The questions about them.
pub trait NamingRecords {
    /// Whether anybody is called this, or was before and it is kept for them. Not for whoever asks, if it is theirs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_called(&self, name: &str, asks: i32) -> Result<bool, StoreError>;

    /// Has somebody be called this, if nobody is, and says whether they are. With `keeps` nobody else can have the
    /// name they had until then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn take_name(
        &self,
        user: i32,
        old: &str,
        new: &str,
        now: i64,
        keeps: bool,
    ) -> Result<bool, StoreError>;

    /// The names that somebody had before and that are kept for them, the latest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn kept_names(&self, user: i32) -> Result<Vec<KeptName>, StoreError>;

    /// Lets one of them go, for anybody to have.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn let_go_of_name(&self, user: i32, kept: i32) -> Result<(), StoreError>;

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
