//! What a room tells the hotel about what is in it.

use std::sync::Arc;

use super::bot::BotEntry;
use super::pet::PetEntry;
use super::visitor::VisitId;
use super::wired::{LinkStanding, LinkWish, Needs, SharedNews, Shipment, VariableEntry};
use crate::furniture::wired::{Family, Form, Offer, Setup};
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
    /// These were taken out all at once, and are back with their owner: they all have the same.
    Cleared(Vec<Item>),
    /// It is a box, and is set to something else.
    Wired(ItemId, Box<Setup>),
    /// Something got a variable that is for good, lost it, or it is another number now.
    Variable(VariableEntry),
    /// Wired gives a user rights in the room, or takes them.
    Rights(i32, bool),
    /// A stack has sent something through a Link, for whatever hears that.
    Sent(Shipment),
    /// Somebody wants something with a Link, and may have it or not.
    Wished(VisitId, ItemId, LinkWish, LinkStanding),
    /// What the room lets others go by, and which of them it goes by itself.
    Declared(Arc<Offer>, Needs),
    /// Something has become of a variable that several rooms go by.
    Shared(SharedNews),
    /// Somebody opens a box, or sends in a form for one of some family, that has something on it which the other rooms of
    /// the owner offer. The room is to be told with [`Command::Consult`](super::Command::Consult) what that is.
    Consulted(VisitId, ItemId, Option<(Family, Box<Form>)>),
    /// Something that happened to a bot.
    Bot(BotEntry),
    /// Something that happened to a pet.
    Pet(PetEntry),
}
