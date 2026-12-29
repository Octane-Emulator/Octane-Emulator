//! What the front of the hotel asks of the database.

use std::collections::HashMap;

use super::{Choices, Countdown, News, Scene, Slot, View, Winner};
use crate::pet::Fauna;
use crate::purse::Booking;
use crate::shop::{Good, Receipt};
use crate::store::StoreError;

/// Somebody has chosen something, and what they get for that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ballot {
    /// Who.
    pub user: i32,
    /// Which of the things in front.
    pub slot: i32,
    /// What.
    pub option: i32,
    /// What they get.
    pub goods: Vec<Good>,
    /// The money they get.
    pub pay: Option<Booking>,
}

/// The questions about it.
pub trait FrontRecords {
    /// What it looks like, with this as the next rare thing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn front_view(&self, countdown: &Countdown) -> Result<View, StoreError>;

    /// Who has done best, by what the hotel has chosen to ask, in their order.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn winners(&self, question: &str) -> Result<Vec<Winner>, StoreError>;

    /// The last news.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn front_news(&self) -> Result<Vec<News>, StoreError>;

    /// What somebody has chosen, or, with nobody named, everybody.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn front_choices(&self, user: Option<i32>) -> Result<HashMap<i32, Choices>, StoreError>;

    /// Has something else in front, and says whether there is such a place.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn arrange_slot(&self, slot: &Slot) -> Result<bool, StoreError>;

    /// Has something else behind it, and says whether there is anything at all. Who is to be seen is not written down.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn arrange_scene(&self, scene: &Scene) -> Result<bool, StoreError>;

    /// Somebody chooses something, for which they get what it is worth. `None` when they had chosen before.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it. Nothing is changed then.
    fn choose_in_front(
        &self,
        ballot: &Ballot,
        fauna: &Fauna,
        now: i64,
    ) -> Result<Option<Receipt>, StoreError>;

    /// Forgets what everybody has chosen of one of them.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn forget_choices(&self, slot: i32) -> Result<(), StoreError>;
}
