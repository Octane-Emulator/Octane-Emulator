//! What a room tells the hotel about what is in it.

use super::bot::BotEntry;
use super::pet::PetEntry;
use super::visitor::VisitId;
use crate::furniture::wired::Setup;
use crate::furniture::{Item, ItemId, Record};

/// Where a room reports what happens to the furniture, the bots and the pets in it.
///
/// A room does not know how they are saved or where they go when they are picked up. Everything
/// that has to outlive the room is entered here as it happens, in the order it happens.
pub trait Ledger: Send + 'static {
    /// Takes an entry. Must not wait: the whole room does, for as long as this takes.
    fn enter(&self, entry: Entry);
}

/// Something that happened to a piece of furniture, a bot or a pet.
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
    /// Somebody has given up what was theirs by [`Command::GiveUp`](super::Command::GiveUp). It is out
    /// of the room, and nowhere else yet.
    GivenUp(VisitId, Box<Item>),
    /// Everybody who is awake, as was asked for with this number.
    Awake(u32, Vec<i32>),
    /// These were taken out all at once, and are back with their owner: they all have the same.
    Cleared(Vec<Item>),
    /// It is a box, and is set to something else.
    Wired(ItemId, Box<Setup>),
    /// Something that happened to a bot.
    Bot(BotEntry),
    /// Something that happened to a pet.
    Pet(PetEntry),
}
