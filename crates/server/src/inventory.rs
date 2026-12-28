//! What somebody has that is in no room.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

use polaris_game::{Bot, BotId, Item, ItemId, Pet, PetId, VisitId};

/// Something that is in one place at a time: in a room, or with whom it belongs to.
pub(crate) trait Belonging: Clone {
    /// What it is known by.
    type Id: Copy + Ord + Hash;

    /// Which one it is.
    fn id(&self) -> Self::Id;
}

impl Belonging for Item {
    type Id = ItemId;

    fn id(&self) -> ItemId {
        self.id
    }
}

impl Belonging for Bot {
    type Id = BotId;

    fn id(&self) -> BotId {
        self.id
    }
}

impl Belonging for Pet {
    type Id = PetId;

    fn id(&self) -> PetId {
        self.id
    }
}

/// Everything of one kind that somebody has and is in no room, for as long as they are in the hotel.
///
/// It is read from the database once, when they come in. Until it has been, whatever is picked up or
/// put down is kept aside: what the database says may be from before or from after it.
#[derive(Debug)]
pub(crate) enum Inventory<T: Belonging> {
    /// What is in it is not known yet.
    Unread(Changes<T>),
    /// This is in it.
    Read(BTreeMap<T::Id, Held<T>>),
}

/// What happened to an inventory nobody has read yet.
#[derive(Debug)]
pub(crate) struct Changes<T: Belonging> {
    /// What came back, or, with nothing beside it, what has gone. The last word on each stands.
    things: HashMap<T::Id, Option<T>>,
    /// Whether the client has asked for the list.
    is_awaited: bool,
    /// Whether the database was asked in vain.
    is_lost: bool,
}

/// Something in an inventory.
#[derive(Debug)]
pub(crate) struct Held<T> {
    thing: T,
    /// The visit it is being put down on. It stays here until the room says that it has it, so that
    /// nothing is lost with a room that never answers.
    going: Option<VisitId>,
}

impl<T> Held<T> {
    const fn resting(thing: T) -> Self {
        Self { thing, going: None }
    }
}

impl<T: Belonging> Default for Changes<T> {
    fn default() -> Self {
        Self {
            things: HashMap::new(),
            is_awaited: false,
            is_lost: false,
        }
    }
}

impl<T: Belonging> Default for Inventory<T> {
    fn default() -> Self {
        Self::Unread(Changes::default())
    }
}

impl<T: Belonging> Inventory<T> {
    /// Fills it with what the database has. Says whether the client is waiting for the list.
    pub(crate) fn fill(&mut self, things: Vec<T>) -> bool {
        let Self::Unread(changes) = self else {
            return false;
        };
        let changes = std::mem::take(changes);
        let mut held: BTreeMap<T::Id, Held<T>> = things
            .into_iter()
            .map(|thing| (thing.id(), Held::resting(thing)))
            .collect();
        for (id, change) in changes.things {
            match change {
                Some(thing) => held.insert(id, Held::resting(thing)),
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

    /// Whether it is known what is in it.
    pub(crate) const fn is_known(&self) -> bool {
        matches!(self, Self::Read(_))
    }

    /// One of the things in it, even if it is being put down.
    pub(crate) fn get(&self, id: T::Id) -> Option<&T> {
        match self {
            Self::Unread(changes) => changes.things.get(&id)?.as_ref(),
            Self::Read(held) => held.get(&id).map(|held| &held.thing),
        }
    }

    /// Everything in it, for a client that asks. Without an answer the client is to have it as soon
    /// as it has been read.
    pub(crate) fn list(&mut self) -> Option<Vec<&T>> {
        match self {
            Self::Unread(changes) => {
                changes.is_awaited = true;
                None
            }
            Self::Read(held) => Some(held.values().map(|held| &held.thing).collect()),
        }
    }

    /// Everything in it that is not on its way to a room, as far as is known.
    pub(crate) fn look(&self) -> impl Iterator<Item = &T> {
        let held = match self {
            Self::Unread(_) => None,
            Self::Read(held) => Some(held.values()),
        };
        let resting = held
            .into_iter()
            .flatten()
            .filter(|held| held.going.is_none());
        resting.map(|held| &held.thing)
    }

    /// How much is in it, as far as is known.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::Unread(changes) => changes.things.values().flatten().count(),
            Self::Read(held) => held.len(),
        }
    }

    /// Something to be put down in a room, unless it is on its way to one already.
    pub(crate) fn send(&mut self, id: T::Id, visit: VisitId) -> Option<T> {
        match self {
            Self::Unread(_) => None,
            Self::Read(held) => held
                .get_mut(&id)
                .filter(|held| held.going.is_none())
                .map(|held| {
                    held.going = Some(visit);
                    held.thing.clone()
                }),
        }
    }

    /// Something in it to be changed, unless it is on its way to a room.
    pub(crate) fn find(&mut self, id: T::Id) -> Option<&mut T> {
        let Self::Read(held) = self else {
            return None;
        };
        held.get_mut(&id)
            .filter(|held| held.going.is_none())
            .map(|held| &mut held.thing)
    }

    /// Everything in it, to be changed, even what is on its way to a room.
    pub(crate) fn all_mut(&mut self) -> impl Iterator<Item = &mut T> {
        let (unread, held) = match self {
            Self::Unread(changes) => (Some(changes.things.values_mut().flatten()), None),
            Self::Read(held) => (None, Some(held.values_mut().map(|held| &mut held.thing))),
        };
        unread
            .into_iter()
            .flatten()
            .chain(held.into_iter().flatten())
    }

    /// Takes something out of it for good, unless it is on its way to a room.
    pub(crate) fn discard(&mut self, id: T::Id) -> Option<T> {
        self.find(id)?;
        match self {
            Self::Unread(_) => None,
            Self::Read(held) => held.remove(&id).map(|held| held.thing),
        }
    }

    /// The room did not take something.
    pub(crate) fn keep(&mut self, id: T::Id) {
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

    /// A room has something now.
    pub(crate) fn remove(&mut self, id: T::Id) {
        match self {
            Self::Unread(changes) => {
                changes.things.insert(id, None);
            }
            Self::Read(held) => {
                held.remove(&id);
            }
        }
    }

    /// Something has come back from a room.
    pub(crate) fn add(&mut self, thing: T) {
        match self {
            Self::Unread(changes) => {
                changes.things.insert(thing.id(), Some(thing));
            }
            Self::Read(held) => {
                held.insert(thing.id(), Held::resting(thing));
            }
        }
    }

    /// Empties it, and says what was in it, but for what is on its way to a room. `None` when that is
    /// not known yet.
    pub(crate) fn clear(&mut self) -> Option<Vec<T::Id>> {
        let Self::Read(held) = self else {
            return None;
        };
        let resting = held.iter().filter(|(_, held)| held.going.is_none());
        let gone: Vec<T::Id> = resting.map(|(&id, _)| id).collect();
        held.retain(|_, held| held.going.is_some());
        Some(gone)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use polaris_game::{Item, ItemId, VisitId};

    use super::Inventory;
    use crate::sample;

    const VISIT: VisitId = VisitId::new(1);

    fn ids(inventory: &mut Inventory<Item>) -> Vec<i32> {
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

    #[test]
    fn what_is_on_its_way_to_a_room_is_not_cleared_away() {
        let mut inventory = Inventory::default();
        inventory.add(sample::item(1, 7));
        inventory.remove(ItemId::new(2));
        assert_eq!((inventory.len(), inventory.clear()), (1, None));
        inventory.fill([1, 2, 3].map(|id| sample::item(id, 7)).into());
        assert_eq!(inventory.len(), 2);

        inventory.send(ItemId::new(3), VISIT);
        assert_eq!(inventory.clear(), Some(vec![ItemId::new(1)]));
        assert_eq!(ids(&mut inventory), [3]);
    }
}
