//! What is given to somebody.

use polaris_game::furniture::Gift;

use crate::furniture::StoredItem;
use crate::purse::Booked;

/// Who somebody is that is to get something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Addressee {
    /// Their number.
    pub id: i32,
    /// Whether they have blocked whoever gives it.
    pub blocks_sender: bool,
    /// Whether they have a badge that is in it.
    pub has_badge: bool,
}

/// A box for something, and whom it goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parcel {
    /// Who gets it.
    pub to: i32,
    /// The piece of furniture that it is a copy of.
    pub wrapping: i32,
    /// What it costs in credits to have it wrapped in that.
    pub costs: i32,
    /// What is written on it. What is in it is not known yet.
    pub card: Gift,
}

/// What somebody has out of a gift.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Unwrapped {
    /// The furniture.
    pub furniture: Vec<StoredItem>,
    /// What the books say of the money, if there was any.
    pub money: Option<Booked>,
}
