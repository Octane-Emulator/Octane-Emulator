//! What somebody has that is in no room.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Debug;
use std::hash::Hash;
use std::sync::Arc;

use octane_game::{Bot, BotId, Item, ItemId, Pet, PetId, Pocket, VisitId};

/// Something that is in one place at a time: in a room, or with whom it belongs to.
pub(crate) trait Belonging: Clone {
    /// What it is known by.
    type Id: Copy + Ord + Hash + Debug;

    /// Which one it is.
    fn id(&self) -> Self::Id;

    /// The number of the kind of furniture it is, if it is any.
    fn article(&self) -> Option<i32> {
        None
    }
}

impl Belonging for Item {
    type Id = ItemId;

    fn id(&self) -> ItemId {
        self.id
    }

    fn article(&self) -> Option<i32> {
        Some(self.definition.id)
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
pub(crate) struct Inventory<T: Belonging> {
    known: Known<T>,
    /// What the rooms go by that they are in, once one asks.
    pocket: Option<Arc<Pocket>>,
}

/// What is known of it.
#[derive(Debug)]
enum Known<T: Belonging> {
    /// What is in it is not known yet.
    Unread(Changes<T>),
    /// This is in it.
    Read(BTreeMap<T::Id, Held<T>>),
}

/// What happened to an inventory nobody has read yet.
#[derive(Debug)]
struct Changes<T: Belonging> {
    /// What came back, or, with nothing beside it, what has gone. The last word on each stands.
    things: HashMap<T::Id, Option<T>>,
    /// Whether the client has asked for the list.
    is_awaited: bool,
    /// Whether the database was asked in vain.
    is_lost: bool,
}

/// Something in an inventory.
#[derive(Debug)]
struct Held<T> {
    thing: T,
    /// The visit it is being put down on. It stays here until the room says that it has it, so that
    /// nothing is lost with a room that never answers.
    going: Option<VisitId>,
}

impl<T> Held<T> {
    const fn resting(thing: T) -> Self {
        Self { thing, going: None }
    }

    /// The thing, unless it is on its way to a room.
    fn at_rest(&self) -> Option<&T> {
        self.going.is_none().then_some(&self.thing)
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
        Self {
            known: Known::Unread(Changes::default()),
            pocket: None,
        }
    }
}

impl<T: Belonging> Inventory<T> {
    /// Has rooms go by this to say how much furniture there is of which kind, now and from now on.
    pub(crate) fn show_in(&mut self, pocket: &Arc<Pocket>) {
        if self.pocket.is_none() {
            self.pocket = Some(Arc::clone(pocket));
            self.show();
        }
    }

    /// What is on its way to a room, or on the table of a trade, does not count.
    fn show(&self) {
        if let (Some(pocket), Known::Read(held)) = (&self.pocket, &self.known) {
            let resting = held.values().filter_map(Held::at_rest);
            pocket.stock(resting.filter_map(T::article));
        }
    }

    /// Something has come into it, in the place of something else if there was any.
    fn count(&self, came: Option<&T>, went: Option<&T>) {
        if let Some(pocket) = &self.pocket {
            if let Some(article) = went.and_then(T::article) {
                pocket.take_out(article);
            }
            if let Some(article) = came.and_then(T::article) {
                pocket.put_in(article);
            }
        }
    }

    /// Fills it with what the database has. Says whether the client is waiting for the list.
    pub(crate) fn fill(&mut self, things: Vec<T>) -> bool {
        let Known::Unread(changes) = &mut self.known else {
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
        self.known = Known::Read(held);
        self.show();
        changes.is_awaited
    }

    /// It could not be read.
    pub(crate) const fn lose(&mut self) {
        if let Known::Unread(changes) = &mut self.known {
            changes.is_lost = true;
        }
    }

    /// Whether it could not be read before, and is worth another try. Says so once.
    pub(crate) const fn is_to_be_read_again(&mut self) -> bool {
        match &mut self.known {
            Known::Unread(changes) => std::mem::replace(&mut changes.is_lost, false),
            Known::Read(_) => false,
        }
    }

    /// Whether it is known what is in it.
    pub(crate) const fn is_known(&self) -> bool {
        matches!(self.known, Known::Read(_))
    }

    /// One of the things in it, even if it is being put down.
    pub(crate) fn get(&self, id: T::Id) -> Option<&T> {
        match &self.known {
            Known::Unread(changes) => changes.things.get(&id)?.as_ref(),
            Known::Read(held) => held.get(&id).map(|held| &held.thing),
        }
    }

    /// One of the things in it that can be taken out: not what is on its way to a room, nor what lies on the table of a
    /// trade. Whoever is to give something up is asked for it by this, and not by [`get`](Self::get), or they keep it.
    pub(crate) fn at_hand(&self, id: T::Id) -> Option<&T> {
        match &self.known {
            Known::Unread(_) => None,
            Known::Read(held) => held.get(&id).and_then(Held::at_rest),
        }
    }

    /// Everything in it, for a client that asks. Without an answer the client is to have it as soon
    /// as it has been read.
    pub(crate) fn list(&mut self) -> Option<Vec<&T>> {
        match &mut self.known {
            Known::Unread(changes) => {
                changes.is_awaited = true;
                None
            }
            Known::Read(held) => Some(held.values().map(|held| &held.thing).collect()),
        }
    }

    /// Everything in it that is not on its way to a room, as far as is known.
    pub(crate) fn look(&self) -> impl Iterator<Item = &T> {
        let held = match &self.known {
            Known::Unread(_) => None,
            Known::Read(held) => Some(held.values()),
        };
        let resting = held
            .into_iter()
            .flatten()
            .filter(|held| held.going.is_none());
        resting.map(|held| &held.thing)
    }

    /// How much is in it, as far as is known.
    pub(crate) fn len(&self) -> usize {
        match &self.known {
            Known::Unread(changes) => changes.things.values().flatten().count(),
            Known::Read(held) => held.len(),
        }
    }

    /// Something to be put down in a room, unless it is on its way to one already.
    pub(crate) fn send(&mut self, id: T::Id, visit: VisitId) -> Option<T> {
        let Known::Read(held) = &mut self.known else {
            return None;
        };
        let held = held.get_mut(&id).filter(|held| held.going.is_none())?;
        held.going = Some(visit);
        let thing = held.thing.clone();
        self.count(None, Some(&thing));
        Some(thing)
    }

    /// Something in it to be changed, unless it is on its way to a room.
    pub(crate) fn find(&mut self, id: T::Id) -> Option<&mut T> {
        let Known::Read(held) = &mut self.known else {
            return None;
        };
        held.get_mut(&id)
            .filter(|held| held.going.is_none())
            .map(|held| &mut held.thing)
    }

    /// Everything in it, to be changed, even what is on its way to a room.
    pub(crate) fn all_mut(&mut self) -> impl Iterator<Item = &mut T> {
        let (unread, held) = match &mut self.known {
            Known::Unread(changes) => (Some(changes.things.values_mut().flatten()), None),
            Known::Read(held) => (None, Some(held.values_mut().map(|held| &mut held.thing))),
        };
        unread
            .into_iter()
            .flatten()
            .chain(held.into_iter().flatten())
    }

    /// Takes something out of it for good, unless it is on its way to a room.
    pub(crate) fn discard(&mut self, id: T::Id) -> Option<T> {
        self.find(id)?;
        let Known::Read(held) = &mut self.known else {
            return None;
        };
        let gone = held.remove(&id).map(|held| held.thing);
        self.count(None, gone.as_ref());
        gone
    }

    /// The room did not take something.
    pub(crate) fn keep(&mut self, id: T::Id) {
        if let Known::Read(held) = &mut self.known
            && let Some(held) = held.get_mut(&id)
            && held.going.take().is_some()
        {
            let thing = held.thing.clone();
            self.count(Some(&thing), None);
        }
    }

    /// A visit is over, and with it everything that was to be put down on it.
    pub(crate) fn keep_all(&mut self, visit: VisitId) {
        if let Known::Read(held) = &mut self.known {
            for held in held.values_mut().filter(|held| held.going == Some(visit)) {
                held.going = None;
            }
            self.show();
        }
    }

    /// A room has something now.
    pub(crate) fn remove(&mut self, id: T::Id) {
        match &mut self.known {
            Known::Unread(changes) => {
                changes.things.insert(id, None);
            }
            Known::Read(held) => {
                let gone = held.remove(&id);
                self.count(None, gone.as_ref().and_then(Held::at_rest));
            }
        }
    }

    /// Something has come back from a room.
    pub(crate) fn add(&mut self, thing: T) {
        match &mut self.known {
            Known::Unread(changes) => {
                changes.things.insert(thing.id(), Some(thing));
            }
            Known::Read(held) => {
                let came = thing.clone();
                let before = held.insert(thing.id(), Held::resting(thing));
                self.count(Some(&came), before.as_ref().and_then(Held::at_rest));
            }
        }
    }

    /// Empties it, and says what was in it, but for what is on its way to a room. `None` when that is
    /// not known yet.
    pub(crate) fn clear(&mut self) -> Option<Vec<T::Id>> {
        let Known::Read(held) = &mut self.known else {
            return None;
        };
        let resting = held.iter().filter(|(_, held)| held.going.is_none());
        let gone: Vec<T::Id> = resting.map(|(&id, _)| id).collect();
        held.retain(|_, held| held.going.is_some());
        self.show();
        Some(gone)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::Arc;

    use octane_game::{Item, ItemId, VisitId};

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
    fn rooms_know_what_furniture_somebody_has() {
        let mut inventory = Inventory::default();
        inventory.add(sample::item(1, 7));
        let pocket = Arc::default();
        inventory.show_in(&pocket);
        let kind = sample::item(1, 7).definition.id;
        assert_eq!(pocket.furniture(), None, "nobody has read it yet");

        inventory.fill([1, 2, 3].map(|id| sample::item(id, 7)).into());
        inventory.add(sample::item(3, 7));
        assert_eq!(pocket.furniture(), Some(3));
        inventory.send(ItemId::new(2), VISIT);
        assert_eq!(pocket.furniture(), Some(2));
        inventory.keep_all(VISIT);
        inventory.keep(ItemId::new(2));
        assert_eq!(pocket.furniture(), Some(3));
        inventory.send(ItemId::new(2), VISIT);
        inventory.remove(ItemId::new(2));
        inventory.discard(ItemId::new(3));
        assert_eq!(pocket.furniture(), Some(1));
        inventory.clear();
        assert_eq!(pocket.holds(kind), Some(false));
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
        assert!(inventory.at_hand(ItemId::new(3)).is_none());
        assert!(inventory.at_hand(ItemId::new(1)).is_some());
        assert_eq!(inventory.clear(), Some(vec![ItemId::new(1)]));
        assert_eq!(ids(&mut inventory), [3]);
    }
}
