//! Tables that things are made on out of other things.
//!
//! The room only says what stands there. What can be made on it, and of what, is the hotel's to know.

use super::Room;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use crate::furniture::ItemId;

/// What somebody wants at such a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Craft {
    /// To see what can be made on it.
    Look,
    /// To know what could be made of these, and maybe more.
    Weigh(Vec<ItemId>),
    /// To make what is called this, of whatever they have.
    Make(String),
    /// To make whatever comes of exactly these.
    Try(Vec<ItemId>),
}

impl<C: Client> Room<C> {
    /// Somebody wants something at a table. They need not be near it, nor have rights in the room.
    pub(super) fn at_altar(&self, visit: VisitId, id: ItemId, craft: Box<Craft>) {
        if self.visitor(visit).is_some() {
            let item = self.ground.arrangement.item(id);
            let altar = item.map(|item| item.definition.id);
            self.ledger.enter(Entry::AtAltar(visit, altar, craft));
        }
    }
}
