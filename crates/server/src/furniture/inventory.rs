//! The furniture somebody has that is in no room.

use std::collections::{BTreeMap, HashMap};

use polaris_game::{Item, ItemId, VisitId};

/// The furniture somebody has that is in no room, for as long as they are in the hotel.
///
/// It is read from the database once, when they come in. Until it has been, whatever is picked up or
/// put down is kept aside: what the database says may be from before or from after it.
#[derive(Debug)]
pub(crate) enum Inventory {
    /// What is in it is not known yet.
    Unread(Changes),
    /// This is in it.
    Read(BTreeMap<ItemId, Held>),
}

/// What happened to an inventory nobody has read yet.
#[derive(Debug, Default)]
pub(crate) struct Changes {
    /// What came back, or, without an item, what has gone. The last word on each stands.
    items: HashMap<ItemId, Option<Item>>,
    /// Whether the client has asked for the list.
    is_awaited: bool,
    /// Whether the database was asked in vain.
    is_lost: bool,
}

/// Something in an inventory.
#[derive(Debug)]
pub(crate) struct Held {
    item: Item,
    /// The visit it is being put down on. It stays here until the room says that it has it, so that
    /// nothing is lost with a room that never answers.
    going: Option<VisitId>,
}

impl Held {
    const fn resting(item: Item) -> Self {
        Self { item, going: None }
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Self::Unread(Changes::default())
    }
}

impl Inventory {
    /// Fills it with what the database has. Says whether the client is waiting for the list.
    pub(crate) fn fill(&mut self, items: Vec<Item>) -> bool {
        let Self::Unread(changes) = self else {
            return false;
        };
        let changes = std::mem::take(changes);
        let mut held: BTreeMap<ItemId, Held> = items
            .into_iter()
            .map(|item| (item.id, Held::resting(item)))
            .collect();
        for (id, change) in changes.items {
            match change {
                Some(item) => held.insert(id, Held::resting(item)),
                None => held.remove(&id),
            };
        }
        *self = Self::Read(held);
        changes.is_awaited
    }

    /// It could not be read.
    pub(crate) const fn lose(&mut self) {
        if let Self::Unread(changes) = self {
            changes.is_lost = true;
        }
    }

    /// Whether it could not be read before, and is worth another try. Says so once.
    pub(crate) const fn is_to_be_read_again(&mut self) -> bool {
        match self {
            Self::Unread(changes) => std::mem::replace(&mut changes.is_lost, false),
            Self::Read(_) => false,
        }
    }

    /// Everything in it, for a client that asks. Without an answer the client is to have it as soon
    /// as it has been read.
    pub(crate) fn list(&mut self) -> Option<Vec<&Item>> {
        match self {
            Self::Unread(changes) => {
                changes.is_awaited = true;
                None
            }
            Self::Read(held) => Some(held.values().map(|held| &held.item).collect()),
        }
    }

    /// A copy to be put down in a room, unless it is on its way to one already.
    pub(crate) fn send(&mut self, id: ItemId, visit: VisitId) -> Option<Item> {
        match self {
            Self::Unread(_) => None,
            Self::Read(held) => held
                .get_mut(&id)
                .filter(|held| held.going.is_none())
                .map(|held| {
                    held.going = Some(visit);
                    held.item.clone()
                }),
        }
    }

    /// The room did not take a copy.
    pub(crate) fn keep(&mut self, id: ItemId) {
        if let Self::Read(held) = self
            && let Some(held) = held.get_mut(&id)
        {
            held.going = None;
        }
    }

    /// A visit is over, and with it everything that was to be put down on it.
    pub(crate) fn keep_all(&mut self, visit: VisitId) {
        if let Self::Read(held) = self {
            for held in held.values_mut().filter(|held| held.going == Some(visit)) {
                held.going = None;
            }
        }
    }

    /// A room has a copy now.
    pub(crate) fn remove(&mut self, id: ItemId) {
        match self {
            Self::Unread(changes) => {
                changes.items.insert(id, None);
            }
            Self::Read(held) => {
                held.remove(&id);
            }
        }
    }

    /// A copy has come back from a room.
    pub(crate) fn add(&mut self, item: Item) {
        match self {
            Self::Unread(changes) => {
                changes.items.insert(item.id, Some(item));
            }
            Self::Read(held) => {
                held.insert(item.id, Held::resting(item));
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use polaris_game::{ItemId, VisitId};

    use super::Inventory;
    use crate::sample;

    const VISIT: VisitId = VisitId::new(1);

    fn ids(inventory: &mut Inventory) -> Vec<i32> {
        let items = inventory.list().unwrap();
        items.iter().map(|item| item.id.get()).collect()
    }

    #[test]
    fn what_happens_before_it_is_read_has_the_last_word() {
        let mut inventory = Inventory::default();
        assert!(inventory.list().is_none());
        inventory.remove(ItemId::new(1));
        inventory.remove(ItemId::new(2));
        inventory.add(sample::item(2, 7));
        inventory.add(sample::item(3, 7));

        let is_awaited = inventory.fill([1, 2, 4].map(|id| sample::item(id, 7)).into());

        assert!(is_awaited);
        assert_eq!(ids(&mut inventory), [2, 3, 4]);
    }

    #[test]
    fn a_copy_is_put_down_once_and_stays_until_the_room_has_it() {
        let mut inventory = Inventory::default();
        assert!(!inventory.fill(vec![sample::item(1, 7)]));
        let id = ItemId::new(1);

        assert!(inventory.send(id, VISIT).is_some());
        assert!(inventory.send(id, VISIT).is_none());
        assert_eq!(ids(&mut inventory), [1]);

        inventory.keep(id);
        assert!(inventory.send(id, VISIT).is_some());
        inventory.keep_all(VisitId::new(2));
        assert!(inventory.send(id, VISIT).is_none());
        inventory.keep_all(VISIT);
        assert!(inventory.send(id, VISIT).is_some());

        inventory.remove(id);
        assert_eq!(ids(&mut inventory), [0; 0]);
    }
}
