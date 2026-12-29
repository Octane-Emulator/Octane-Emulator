//! What is asked about who may do what.

use super::{Deed, Loan, Own};
use crate::store::StoreError;

/// A value of somebody's own that is set, or taken away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnChange {
    /// Whose.
    pub user: i32,
    /// Which permission.
    pub key: String,
    /// What they have of it from now on, or `None` when their rank says so again.
    pub own: Option<Own>,
    /// Who has done that.
    pub by: (i32, String),
    /// How that came about.
    pub via: String,
    /// When, in seconds since 1970.
    pub at: i64,
}

/// Who may do what, whatever their rank says.
pub trait PermissionRecords {
    /// What these people have of their own that counts now, by the names of the permissions.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not answer.
    fn own_permissions(&self, users: &[i32], now: i64) -> Result<Vec<(i32, Own)>, StoreError>;

    /// Changes what somebody has of their own and writes down that this was done. `false` when it was to be taken
    /// away and there was nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not answer. Then nothing is changed.
    fn change_own_permission(&self, change: &OwnChange) -> Result<bool, StoreError>;

    /// The last things that were done, the newest first: to somebody, or to anybody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not answer.
    fn permission_deeds(&self, user: Option<i32>, most: i32) -> Result<Vec<Deed>, StoreError>;

    /// The rank somebody has for a while, if they have one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not answer.
    fn rank_on_loan(&self, user: i32) -> Result<Option<Loan>, StoreError>;
}
