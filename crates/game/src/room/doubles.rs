//! What is only a double of some furniture.
//!
//! Wired puts doubles down, and they are as good as any other furniture as long as the room is open: people move
//! them, use them and sit on them. But they belong to nobody, nobody outside of the room knows of them, and they are
//! gone when it closes.

use std::collections::BTreeMap;

use super::Room;
use super::visitor::{Client, VisitId};
use crate::furniture::ItemId;

/// The doubles in a room.
#[derive(Debug)]
pub(super) struct Doubles {
    /// The number of the next. None is given out twice, or clients would take a new one for one that is gone.
    next: i32,
    /// Whose box has put each of them there.
    from: BTreeMap<ItemId, i32>,
}

impl Default for Doubles {
    fn default() -> Self {
        Self {
            next: ItemId::FIRST_DOUBLE,
            from: BTreeMap::new(),
        }
    }
}

impl Doubles {
    /// The number of the next, unless there are none left. It is only used up once [something has it](Self::note).
    pub(super) fn next(&self) -> Option<ItemId> {
        Some(ItemId::new(self.next)).filter(|id| id.is_double())
    }

    /// The next stands in the room, put there by a box of this user's.
    pub(super) fn note(&mut self, id: ItemId, owner: i32) {
        self.next = id.get().saturating_add(1);
        self.from.insert(id, owner);
    }

    /// Something is gone from the room.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.from.remove(&id);
    }
}

impl<C: Client> Room<C> {
    /// Whether somebody may take a double away: whoever owns the room, or the box it comes from. Those who may do as
    /// they like in any room may not.
    pub(super) fn may_dissolve(&self, visit: VisitId, id: ItemId) -> bool {
        let from = self.doubles.from.get(&id).copied();
        self.visitor(visit).is_some_and(|visitor| {
            let user = visitor.profile.id;
            // What the room is filled with to see how much it can carry is the owner's.
            user == self.settings.owner.id || (user > 0 && from == Some(user))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Doubles;
    use crate::furniture::ItemId;

    #[test]
    fn a_number_is_used_up_once_something_has_it() {
        let mut doubles = Doubles::default();
        let first = ItemId::new(2_147_401_728);
        assert_eq!(doubles.next(), Some(first));
        assert_eq!(doubles.next(), Some(first));
        doubles.note(first, 7);
        doubles.forget(first);
        assert_eq!(doubles.next(), Some(ItemId::new(2_147_401_729)));
        doubles.note(ItemId::new(2_147_418_111), 7);
        assert_eq!(doubles.next(), None);
    }

    #[test]
    fn the_numbers_of_doubles_are_theirs_alone() {
        let is_double = |id| ItemId::new(id).is_double();
        assert!(is_double(2_147_401_728) && is_double(2_147_418_111));
        assert!(!is_double(2_147_401_727) && !is_double(2_147_418_112) && !is_double(1));
    }
}
