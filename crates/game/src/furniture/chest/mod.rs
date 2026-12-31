//! Chests: furniture that coins or other furniture is kept in.
//!
//! What is in a chest is no longer in anybody's inventory, and goes wherever the chest does. The hotel moves things in and
//! out, as it has to be written down whose they are, and whoever has the [`Chest`] goes by what it says is in there now.
//! Its owner says who may look into it and give something to it, how much of its room it is to use, and whether wired may
//! give people what is in it.

mod care;
mod look;
mod packet;
mod preview;
mod refusal;
mod stowed;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

pub use self::care::{Access, Alert, Alerts, Care, Lid, Lock, Plan, Watch};
pub(crate) use self::look::{appearance, is_opened, write_look};
pub use self::packet::{
    Settled, arranged, coins, contents, furniture, history, moved, objection, opened, refused,
    settled, upgraded, write_dealt, write_terms,
};
pub use self::preview::{Order, Preview, Seeds, Showcase, in_order, shown};
pub use self::refusal::Refusal;
pub use self::stowed::{Sort, Stowed, Term, sum_up};
use super::item::ItemId;

/// How many lines there are in the history of a chest.
const HISTORY: usize = 50;

/// What a chest is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Keeps {
    /// Coins.
    Coins,
    /// Furniture.
    Furniture,
}

/// How large a chest is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// What it is for.
    pub keeps: Keeps,
    /// Whether it is a small one for beginners, which never becomes larger, and which wired has no use for.
    pub is_starter: bool,
}

impl Keeps {
    /// The number clients and the database know it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Coins => 0,
            Self::Furniture => 1,
        }
    }
}

impl Size {
    /// How often one can be made larger.
    #[must_use]
    pub const fn most_levels(self) -> i32 {
        match self.keeps {
            _ if self.is_starter => 0,
            Keeps::Furniture => 9,
            Keeps::Coins => 19,
        }
    }

    /// How much there is room for in one that has been made larger so many times.
    #[must_use]
    pub fn room(self, level: i32) -> i32 {
        let step = match self.keeps {
            _ if self.is_starter => return 100,
            Keeps::Furniture => 1_000,
            Keeps::Coins => 5_000,
        };
        let level = level.clamp(0, self.most_levels());
        level.saturating_add(1).saturating_mul(step)
    }
}

/// A chest, and what is in it.
#[derive(Debug)]
pub struct Chest {
    /// Which piece of furniture it is.
    pub id: ItemId,
    /// How large it is.
    pub size: Size,
    /// Whether only its owner may take something out of it as long as wired has no use for it, in this hotel.
    pub is_for_its_owner: bool,
    /// What lots are drawn with for what it shows and gives away.
    pub seeds: Seeds,
    inside: RwLock<Inside>,
}

/// Two are the same if they are the same piece of furniture.
impl PartialEq for Chest {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

/// What is in a chest, and how it is set.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Inside {
    /// How often it has been made larger.
    pub level: i32,
    /// How its owner has set it.
    pub care: Care,
    /// The coins in it.
    pub coins: i32,
    /// The furniture in it, the oldest first.
    pub furniture: Vec<Stowed>,
    /// What has been put in and taken out of late, the last first.
    pub history: VecDeque<Entry>,
    /// Whether anybody is looking into it.
    pub is_looked_into: bool,
    /// Where it stands, unless its owner has it in no room.
    pub stands: Option<Spot>,
    /// How much is on its way into it, for which there has to be room left.
    pub arriving: i32,
    /// Whether somebody is about to write down how it is set.
    pub is_due: bool,
}

/// Where a chest stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    /// The number of the room.
    pub room: i32,
    /// Whose it is there.
    pub owner: i32,
    /// What they are called.
    pub name: Arc<str>,
}

/// Something that was put into a chest, or taken out of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// When, in milliseconds since 1970.
    pub at: i64,
    /// Who did.
    pub name: String,
    /// How much was put in, or, below zero, taken out.
    pub amount: i32,
}

impl Chest {
    /// One with this in it.
    #[must_use]
    pub const fn new(
        id: ItemId,
        size: Size,
        is_for_its_owner: bool,
        seeds: Seeds,
        inside: Inside,
    ) -> Self {
        Self {
            id,
            size,
            is_for_its_owner,
            seeds,
            inside: RwLock::new(inside),
        }
    }

    /// What is in it now.
    // Nothing panics while it holds this, and it would be whole if anything did.
    pub fn inside(&self) -> RwLockReadGuard<'_, Inside> {
        self.inside.read().unwrap_or_else(PoisonError::into_inner)
    }

    /// The same, to change something about it.
    pub fn inside_mut(&self) -> RwLockWriteGuard<'_, Inside> {
        self.inside.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// How much there is room for in it at most.
    #[must_use]
    pub fn room(&self) -> i32 {
        self.size.room(self.inside().level)
    }

    /// How much its owner has it keep.
    #[must_use]
    pub fn capacity(&self) -> i32 {
        let inside = self.inside();
        let room = self.size.room(inside.level);
        inside
            .care
            .keeps_at_most
            .map_or(room, |most| most.min(room))
    }

    /// How much is in it: coins, or pieces of furniture.
    #[must_use]
    pub fn amount(&self) -> i32 {
        let inside = self.inside();
        match self.size.keeps {
            Keeps::Coins => inside.coins,
            Keeps::Furniture => i32::try_from(inside.furniture.len()).unwrap_or(i32::MAX),
        }
    }

    /// How much more its owner has it keep.
    #[must_use]
    pub fn space(&self) -> i32 {
        let expected = self.amount().saturating_add(self.inside().arriving);
        self.capacity().saturating_sub(expected).max(0)
    }

    /// How much of this there would be no room for in it.
    #[must_use]
    pub fn past(&self, amount: i32) -> i32 {
        amount.saturating_sub(self.space()).max(0)
    }

    /// Where it stands, if it does anywhere.
    #[must_use]
    pub fn stands(&self) -> Option<Spot> {
        self.inside().stands.clone()
    }

    /// Whether somebody is to write down how it is set, from now on. Says whether somebody was about to before.
    pub fn is_to_be_written(&self, is_due: bool) -> bool {
        std::mem::replace(&mut self.inside_mut().is_due, is_due)
    }

    /// So much is on its way into it, or, below zero, is not any more: it is in there now, or does not come.
    pub fn expect(&self, amount: i32) {
        let arriving = &mut self.inside_mut().arriving;
        *arriving = arriving.saturating_add(amount).max(0);
    }

    /// Whether wired may do something with it.
    #[must_use]
    pub fn answers_wired(&self) -> bool {
        self.inside().care.answers_wired
    }

    /// Whether wired opens and shuts it, by its state.
    #[must_use]
    pub fn is_steered(&self) -> bool {
        self.inside().care.lid == Lid::ByWired
    }

    /// Whether it is locked.
    #[must_use]
    pub fn is_locked(&self) -> bool {
        self.inside().care.lock.is_locked
    }

    /// Locks it. Says whether it was not.
    pub fn lock(&self) -> bool {
        !std::mem::replace(&mut self.inside_mut().care.lock.is_locked, true)
    }

    /// Writes down that something was put in or taken out.
    pub fn note(&self, entry: Entry) {
        let mut inside = self.inside_mut();
        inside.history.push_front(entry);
        inside.history.truncate(HISTORY);
    }

    /// Takes out so many coins, or all there are if there are fewer. Says how many.
    pub fn take_coins(&self, most: i32) -> i32 {
        let coins = &mut self.inside_mut().coins;
        let taken = most.min(*coins).max(0);
        *coins = coins.saturating_sub(taken);
        taken
    }

    /// Puts in so many coins.
    pub fn put_coins(&self, coins: i32) {
        let inside = &mut self.inside_mut().coins;
        *inside = inside.saturating_add(coins);
    }

    /// Takes out the oldest furniture that is like this, and no more than so much.
    pub fn take(&self, most: usize, mut is_wanted: impl FnMut(&Stowed) -> bool) -> Vec<Stowed> {
        let mut taken = Vec::new();
        let furniture = &mut self.inside_mut().furniture;
        furniture.retain(|stowed| {
            let is_taken = taken.len() < most && is_wanted(stowed);
            if is_taken {
                taken.push(stowed.clone());
            }
            !is_taken
        });
        taken
    }

    /// Takes out what is given away next, and no more than so much. Where it is any, this luck says which.
    pub fn draw(&self, order: Order, luck: i64, most: usize) -> Vec<Stowed> {
        let mut inside = self.inside_mut();
        let ids = in_order(&inside, order, self.seeds, luck, most);
        let place: HashMap<i32, usize> = ids.iter().copied().zip(0..).collect();
        let mut sorted = ids;
        sorted.sort_unstable();
        let mut drawn = Vec::with_capacity(sorted.len());
        inside.furniture.retain(|stowed| {
            let is_drawn = sorted.binary_search(&stowed.id).is_ok();
            if is_drawn {
                drawn.push(stowed.clone());
            }
            !is_drawn
        });
        drawn.sort_by_key(|stowed| place.get(&stowed.id).copied());
        drawn
    }

    /// Puts something in, be it for the first time or because it did not come out after all. What came in together stays
    /// together.
    pub fn put(&self, stowed: impl IntoIterator<Item = Stowed>) {
        let furniture = &mut self.inside_mut().furniture;
        furniture.extend(stowed);
        furniture.sort_by_key(|stowed| (stowed.batch, stowed.id));
    }
}

#[cfg(test)]
mod tests {
    use super::{Chest, Entry, Inside, Keeps, Order, Seeds, Size, Stowed};
    use crate::furniture::ItemId;

    pub(super) fn chest(keeps: Keeps, inside: Inside) -> Chest {
        let size = Size {
            keeps,
            is_starter: false,
        };
        Chest::new(ItemId::new(5), size, true, Seeds::default(), inside)
    }

    #[test]
    fn a_chest_grows_a_step_at_a_time() {
        let size = |keeps, is_starter| Size { keeps, is_starter };
        let coins = size(Keeps::Coins, false);
        assert_eq!(
            [0, 1, 19, 20, -1].map(|level| coins.room(level)),
            [5_000, 10_000, 100_000, 100_000, 5_000]
        );
        let furniture = size(Keeps::Furniture, false);
        assert_eq!(
            [0, 9, 10].map(|level| furniture.room(level)),
            [1_000, 10_000, 10_000]
        );
        let starter = size(Keeps::Furniture, true);
        assert_eq!((starter.room(5), starter.most_levels()), (100, 0));
    }

    #[test]
    fn an_owner_can_have_it_keep_less() {
        let chest = chest(Keeps::Coins, Inside::default());
        assert_eq!((chest.capacity(), chest.space()), (5_000, 5_000));
        chest.inside_mut().coins = 40;
        for (most, capacity, space) in [
            (Some(50), 50, 10),
            (Some(0), 0, 0),
            (Some(9_999), 5_000, 4_960),
        ] {
            chest.inside_mut().care.keeps_at_most = most;
            assert_eq!((chest.capacity(), chest.space()), (capacity, space));
        }
    }

    #[test]
    fn what_did_not_come_out_is_back_in_its_place() {
        let chest = chest(Keeps::Furniture, Inside::default());
        let stowed = |id, batch| Stowed {
            id,
            batch,
            ..Stowed::default()
        };
        chest.put([stowed(3, 1), stowed(1, 2), stowed(2, 1)]);
        let taken = chest.take(5, |stowed| [2, 9].contains(&stowed.id));
        assert_eq!(taken.len(), 1);
        assert_eq!(chest.amount(), 2);
        chest.put(taken);
        let order: Vec<i32> = chest
            .inside()
            .furniture
            .iter()
            .map(|stowed| stowed.id)
            .collect();
        assert_eq!(order, [2, 3, 1]);
    }

    #[test]
    fn no_more_comes_out_than_there_is() {
        let chest = chest(Keeps::Coins, Inside::default());
        chest.put_coins(7);
        assert_eq!(
            [3, -1, 9, 1].map(|most| chest.take_coins(most)),
            [3, 0, 4, 0]
        );

        let chest = super::tests::chest(Keeps::Furniture, Inside::default());
        chest.put((1..6).map(|id| Stowed {
            id,
            ..Stowed::default()
        }));
        let ids = |stowed: Vec<Stowed>| -> Vec<i32> { stowed.iter().map(|s| s.id).collect() };
        assert_eq!(ids(chest.draw(Order::Newest, 0, 2)), [5, 4]);
        assert_eq!(ids(chest.take(1, |stowed| stowed.id > 1)), [2]);
        assert_eq!(ids(chest.draw(Order::Oldest, 0, 9)), [1, 3]);
    }

    #[test]
    fn there_is_no_room_twice() {
        let chest = chest(Keeps::Coins, Inside::default());
        chest.expect(4_990);
        assert_eq!((chest.space(), chest.amount()), (10, 0));
        chest.expect(-4_990);
        chest.put_coins(4_990);
        assert_eq!(chest.space(), 10);
    }

    #[test]
    fn only_the_last_fifty_things_are_remembered() {
        let chest = chest(Keeps::Coins, Inside::default());
        for amount in 0..60 {
            chest.note(Entry {
                at: 0,
                name: String::new(),
                amount,
            });
        }
        let inside = chest.inside();
        let latest = inside.history.front().map(|entry| entry.amount);
        assert_eq!((inside.history.len(), latest), (50, Some(59)));
    }
}
