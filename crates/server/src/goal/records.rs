//! What the goals ask of the database.

use super::{Goal, Share, Won};
use crate::front::Winner;
use crate::pet::Fauna;
use crate::shop::{Good, Receipt};
use crate::store::StoreError;

/// The questions about them.
pub trait GoalRecords {
    /// What everybody works for now, if there is anything.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn goal(&self) -> Result<Option<Goal>, StoreError>;

    /// What somebody has done for a goal.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn goal_share(&self, goal: i32, user: i32) -> Result<Share, StoreError>;

    /// Who have done most for a goal, by what it is called, up to so many.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn goal_leaders(&self, code: &str, most: i32) -> Result<Vec<Winner>, StoreError>;

    /// Somebody chooses something for a goal, and it says whether that counts. They choose once.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn choose_for_goal(&self, goal: i32, choice: (i32, i32), now: i64) -> Result<bool, StoreError>;

    /// What somebody has won with goals that are over and has not fetched.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn goal_prizes(&self, user: i32, now: i64) -> Result<Vec<Won>, StoreError>;

    /// Whether somebody has fetched what there is by this name.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn has_fetched(&self, name: &str, user: i32) -> Result<bool, StoreError>;

    /// Gives somebody what there is by this name, once. `None` when they have had it, or when it cannot be made.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn fetch_prize(
        &self,
        name: &str,
        user: i32,
        goods: &[Good],
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError>;
}
