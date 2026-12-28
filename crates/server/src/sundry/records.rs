//! What the hotel keeps of them.

use super::{Discord, Look, Outcome, RoomWith};
use crate::pet::Fauna;
use crate::shop::Receipt;
use crate::store::StoreError;

/// What somebody asks for that is had for nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// Who.
    pub user: i32,
    /// What it is called.
    pub name: String,
    /// Which of them they would like.
    pub choice: Option<i32>,
    /// When.
    pub now: i64,
}

/// The database, for these.
pub trait SundryRecords {
    /// The looks somebody can begin with, in order.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn first_looks(&self) -> Result<Vec<Look>, StoreError>;

    /// What somebody lets Discord know.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn discord_of(&self, user: i32) -> Result<Discord, StoreError>;

    /// Notes what somebody lets Discord know from now on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_discord(&self, user: i32, discord: &Discord) -> Result<(), StoreError>;

    /// The rooms somebody's furniture is in, the one with most of it first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn rooms_with(&self, user: i32) -> Result<Vec<RoomWith>, StoreError>;

    /// How much of somebody's furniture is in a room.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn much_in(&self, user: i32, room: i32) -> Result<i32, StoreError>;

    /// Whether somebody has had something that is had for nothing, or there is no such thing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn has_claimed(&self, user: i32, name: &str) -> Result<bool, StoreError>;

    /// Gives it to somebody and writes that down, or neither. `is_known` says whether there is such furniture.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it could not be done.
    fn claim(
        &self,
        claim: &Claim,
        is_known: &dyn Fn(i32) -> bool,
        fauna: &Fauna,
    ) -> Result<(Outcome, Receipt), StoreError>;

    /// Whether there are copies of a piece with numbers on them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn is_numbered(&self, article: i32) -> Result<bool, StoreError>;
}
