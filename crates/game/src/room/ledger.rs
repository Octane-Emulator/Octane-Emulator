//! What a room tells the hotel about the furniture in it.

use super::visitor::VisitId;
use crate::furniture::{Item, ItemId, Record};

/// Where a room reports what happens to the furniture in it.
///
/// A room does not know how furniture is saved or where it goes when it is picked up. Everything
/// that has to outlive the room is entered here as it happens, in the order it happens.
pub trait Ledger: Send + 'static {
    /// Takes an entry. Must not wait: the whole room does, for as long as this takes.
    fn enter(&self, entry: Entry);
}

/// Something that happened to a piece of furniture.
#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    /// It was put in the room by [`Command::Place`](super::Command::Place).
    Placed(VisitId, Record),
    /// It could not be put in the room by whom, and stays where it was.
    Refused(VisitId, ItemId),
    /// Something about it has changed: where it is, or its state.
    Changed(Record),
    /// It was taken out of the room by whom, and is back with its owner.
    PickedUp(VisitId, Box<Item>),
    /// These were taken out all at once, and are back with their owner: they all have the same.
    Cleared(Vec<Item>),
}
