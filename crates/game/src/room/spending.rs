//! Things that are gone once somebody has used them, and have become something the hotel writes down.

use super::Room;
use super::adorning::Objection;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use crate::furniture::ItemId;

/// What somebody uses something up for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// To have what is in it in their wardrobe.
    Clothes,
}

impl<C: Client> Room<C> {
    /// Whether the hotel is seeing to what something becomes. It stays where it is until then.
    pub(super) fn is_being_used_up(&self, id: ItemId) -> bool {
        self.spending.contains(&id)
    }

    /// Whether something is about to go, and so is not to be taken or used up any more.
    pub(super) fn is_going(&self, id: ItemId) -> bool {
        self.is_being_used_up(id) || self.is_broken(id) || self.is_opening(id)
    }

    /// Somebody uses up something of theirs, which is theirs for good.
    pub(super) fn use_up(&mut self, visit: VisitId, id: ItemId, end: End) {
        let Some(user) = self.visitor(visit).map(|visitor| visitor.profile.id) else {
            return;
        };
        let item = self.ground.arrangement.item(id);
        let Some(item) = item.filter(|item| item.owner.id == user) else {
            return;
        };
        if end == End::Clothes && self.check_rights(visit).is_err() {
            self.ledger
                .enter(Entry::Objected(visit, Objection::MayNotRedeem));
            return;
        }
        if item.rented_for >= 0 || self.is_going(id) {
            return;
        }
        self.ledger
            .enter(Entry::UsedUp(visit, end, Box::new(item.clone())));
        self.spending.push(id);
    }

    /// The hotel has seen to it: something is used up, or stays what it was.
    pub(super) fn spent(&mut self, id: ItemId, is_gone: bool) {
        let known = self.spending.len();
        self.spending.retain(|&other| other != id);
        if is_gone && self.spending.len() < known {
            self.do_away_with(id);
        }
    }
}
