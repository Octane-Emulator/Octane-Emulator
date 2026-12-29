//! What badges that people draw ask of the database.

use super::{Emblem, Terms};
use crate::purse::{Booked, Booking};
use crate::store::StoreError;

/// What comes of drawing one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// It is there, and what was paid for it is.
    Done(Option<Booked>),
    /// They have not enough.
    TooPoor,
}

/// The questions about them.
pub trait EmblemRecords {
    /// Where they go and what they cost, if anybody has said.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn emblem_terms(&self) -> Result<Option<Terms>, StoreError>;

    /// The code, the name and the description of every one there is.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn emblem_texts(&self) -> Result<Vec<(String, String, String)>, StoreError>;

    /// Those of somebody, the oldest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn emblems(&self, user: i32) -> Result<Vec<Emblem>, StoreError>;

    /// The one of this code, whoever drew it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn emblem(&self, code: &str) -> Result<Option<Emblem>, StoreError>;

    /// Keeps a new one, gives whoever drew it the badge and has them pay for it: all of that, or nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn draw_emblem(&self, emblem: &Emblem, price: Option<&Booking>) -> Result<Drawn, StoreError>;

    /// Has one that was there be another one, and whoever has the badge have that.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn redraw_emblem(&self, emblem: &Emblem, before: &str) -> Result<(), StoreError>;

    /// Does away with one, and with the badge of whoever drew it.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn drop_emblem(&self, emblem: &Emblem) -> Result<(), StoreError>;
}
