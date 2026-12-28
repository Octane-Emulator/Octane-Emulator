//! What somebody puts before a chest to have it put in.
//!
//! They put it on the counter, agree to it, and say so once more a moment later. Only then does it go in. Until then it is
//! theirs, but can go nowhere else.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use polaris_game::furniture::Mount;
use polaris_game::furniture::chest::{Chest, Keeps, Refusal};
use polaris_game::{Item, ItemId};

use crate::furniture::Article;

/// How much there can be on a counter.
pub const MOST_OFFERED: usize = 1_500;

/// Of how many kinds.
const MOST_KINDS: usize = 9;

/// How long somebody has for it.
pub const TIME: Duration = Duration::from_secs(300);

/// How long they have to look at it before they can say that they mean it.
const PAUSE: Duration = Duration::from_millis(2_500);

/// Why something does not go on the counter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mistake {
    /// It is not theirs, or nothing that the chest takes.
    Unfit,
    /// There is too much on it.
    TooMuch,
    /// There are too many kinds of things on it.
    TooManyKinds,
    /// There is no more room in the chest.
    NoRoom,
}

impl Mistake {
    /// The number a client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Unfit => 0,
            Self::TooMuch => 1,
            Self::TooManyKinds => 2,
            Self::NoRoom => 9,
        }
    }

    /// Whether whatever else they put there goes the same way.
    #[must_use]
    pub const fn is_final(self) -> bool {
        matches!(self, Self::TooMuch | Self::NoRoom)
    }
}

/// Something on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// What.
    pub item: Item,
    /// How many coins it is worth, which goes into the chest in its place if that is for coins.
    pub coins: i32,
    /// What goes for one kind of thing.
    kind: Kind,
}

/// What two things have in common that go for one kind.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Kind {
    /// They are copies of the same, and if they are posters, of the same poster.
    Like(i32, String),
    /// Nothing is like it.
    Only(ItemId),
}

impl Offer {
    /// A copy of this piece, worth so many coins.
    #[must_use]
    pub fn new(item: Item, article: &Article, coins: i32) -> Self {
        let definition = &item.definition;
        let kind = if !article.is_stackable || item.limited.is_some() {
            Kind::Only(item.id)
        } else if definition.mount == Mount::Wall && definition.name == "poster" {
            Kind::Like(definition.id, item.state.clone())
        } else {
            Kind::Like(definition.id, String::new())
        };
        Self { item, coins, kind }
    }
}

/// A counter, and who stands at it.
#[derive(Debug, Clone)]
pub struct Counter {
    /// Who.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// The room they are in.
    pub room: i32,
    /// The chest.
    pub chest: Arc<Chest>,
    /// Whose the chest is.
    pub owner: i32,
    /// What is on it.
    pub offers: Vec<Offer>,
    /// Of which kinds.
    kinds: HashSet<Kind>,
    /// Until when they have time.
    pub lapses_at: Instant,
    /// When they agreed to what is on it, if they do.
    agreed_at: Option<Instant>,
}

/// Whether a piece of furniture may go into a chest at all: somebody could trade it, and it holds nothing itself.
#[must_use]
pub fn is_kept(item: &Item, article: &Article) -> bool {
    item.rented_for < 0 && article.is_tradable && article.is_storable && item.chest.is_none()
}

impl Counter {
    /// An empty one.
    #[must_use]
    pub fn new((user, name): (i32, String), room: i32, chest: Arc<Chest>, now: Instant) -> Self {
        Self {
            user,
            name,
            room,
            owner: chest.stands().map_or(0, |spot| spot.owner),
            chest,
            offers: Vec::new(),
            kinds: HashSet::new(),
            lapses_at: now.checked_add(TIME).unwrap_or(now),
            agreed_at: None,
        }
    }

    /// Whether it is for coins.
    #[must_use]
    pub fn is_for_coins(&self) -> bool {
        self.chest.size.keeps == Keeps::Coins
    }

    /// How many coins all that is on it is worth.
    #[must_use]
    pub fn coins(&self) -> i32 {
        let coins = self.offers.iter().map(|offer| offer.coins);
        coins.fold(0, i32::saturating_add)
    }

    /// Whether something can go on it as well.
    ///
    /// # Errors
    ///
    /// Why it cannot.
    pub fn takes(&self, offer: &Offer) -> Result<(), Mistake> {
        let is_for_coins = self.is_for_coins();
        if is_for_coins && offer.coins <= 0 {
            return Err(Mistake::Unfit);
        }
        if self.offers.len() >= MOST_OFFERED {
            return Err(Mistake::TooMuch);
        }
        if self.kinds.len() >= MOST_KINDS && !self.kinds.contains(&offer.kind) {
            return Err(Mistake::TooManyKinds);
        }
        let amount = if is_for_coins {
            self.coins().saturating_add(offer.coins)
        } else {
            i32::try_from(self.offers.len().saturating_add(1)).unwrap_or(i32::MAX)
        };
        if amount > self.chest.space() {
            return Err(Mistake::NoRoom);
        }
        Ok(())
    }

    /// Puts something on it, once they have not agreed yet.
    pub fn put(&mut self, offer: Offer) {
        self.kinds.insert(offer.kind.clone());
        self.offers.push(offer);
        self.agreed_at = None;
    }

    /// Whether they may still put something on it, as they have not agreed.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.agreed_at.is_none()
    }

    /// Takes these off it. They have not agreed any more if there were any.
    pub fn take_back(&mut self, items: &[ItemId]) -> Vec<Offer> {
        let (back, left): (Vec<Offer>, Vec<Offer>) = std::mem::take(&mut self.offers)
            .into_iter()
            .partition(|offer| items.contains(&offer.item.id));
        self.kinds = left.iter().map(|offer| offer.kind.clone()).collect();
        self.offers = left;
        if !back.is_empty() {
            self.agreed_at = None;
        }
        back
    }

    /// They agree to what is on it.
    pub fn agree(&mut self, now: Instant) {
        self.agreed_at.get_or_insert(now);
    }

    /// Whether they mean it, if they say so now.
    ///
    /// # Errors
    ///
    /// Why nothing comes of it.
    pub fn confirm(&self, now: Instant) -> Result<(), Refusal> {
        let agreed_at = self.agreed_at.ok_or(Refusal::NotAgreed)?;
        if now.saturating_duration_since(agreed_at) < PAUSE {
            return Err(Refusal::TooFast);
        }
        if now >= self.lapses_at {
            return Err(Refusal::TooLate);
        }
        if self
            .chest
            .stands()
            .is_none_or(|spot| spot.room != self.room)
        {
            return Err(Refusal::ChestGone);
        }
        if self.offers.is_empty() {
            return Err(Refusal::Empty);
        }
        let has_room = if self.is_for_coins() {
            self.coins() <= self.chest.space()
        } else {
            self.chest.space() > 0
        };
        if has_room { Ok(()) } else { Err(Refusal::Full) }
    }

    /// As much of what is on it as there is room for in the chest, and what is left over.
    #[must_use]
    pub fn split(&self) -> (Vec<Offer>, Vec<Offer>) {
        let mut offers = self.offers.clone();
        let room = if self.is_for_coins() {
            offers.len()
        } else {
            usize::try_from(self.chest.space()).unwrap_or(0)
        };
        let left = offers.split_off(room.min(offers.len()));
        (offers, left)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use polaris_game::furniture::Mount;
    use polaris_game::furniture::chest::{Chest, Inside, Keeps, Refusal, Seeds, Size, Spot};
    use polaris_game::{Definition, ItemId};

    use super::{Counter, Mistake, Offer, TIME};
    use crate::sample;

    fn counter(keeps: Keeps, room: i32, now: Instant) -> Counter {
        let size = Size {
            keeps,
            is_starter: false,
        };
        let mut inside = Inside {
            stands: Some(Spot { room: 3, owner: 8 }),
            ..Inside::default()
        };
        inside.care.keeps_at_most = Some(room);
        let chest = Chest::new(ItemId::new(50), size, true, Seeds::default(), inside);
        Counter::new((7, "Ada".to_owned()), 3, Arc::new(chest), now)
    }

    fn offer(id: i32, kind: i32, state: &str, coins: i32) -> Offer {
        let mut article = sample::article(1);
        article.is_stackable = kind > 0;
        let mut item = sample::item(id, 7);
        state.clone_into(&mut item.state);
        item.definition = Arc::new(Definition {
            id: kind,
            name: if state.is_empty() { "chair" } else { "poster" }.to_owned(),
            mount: if state.is_empty() {
                Mount::Floor
            } else {
                Mount::Wall
            },
            ..Definition::clone(&item.definition)
        });
        Offer::new(item, &article, coins)
    }

    #[test]
    fn there_are_nine_kinds_of_things_at_most() {
        let mut counter = counter(Keeps::Furniture, 100, Instant::now());
        for (id, state) in (1..).zip(["1", "1", "2", "3", "4", "5", "6", "7"]) {
            let offer = offer(id, 4, state, 0);
            counter.takes(&offer).unwrap();
            counter.put(offer);
        }
        for id in 20..22 {
            counter.put(offer(id, 0, "", 0));
        }
        assert_eq!(
            counter.takes(&offer(30, 0, "", 0)),
            Err(Mistake::TooManyKinds)
        );
        assert_eq!(
            counter.takes(&offer(30, 4, "8", 0)),
            Err(Mistake::TooManyKinds)
        );
        assert_eq!(counter.takes(&offer(30, 4, "7", 0)), Ok(()));
    }

    #[test]
    fn there_is_room_for_so_many_coins() {
        let mut counter = counter(Keeps::Coins, 100, Instant::now());
        assert_eq!(counter.takes(&offer(1, 4, "", 0)), Err(Mistake::Unfit));
        for id in 1..3 {
            let offer = offer(id, 4, "", 50);
            counter.takes(&offer).unwrap();
            counter.put(offer);
        }
        assert_eq!(counter.takes(&offer(3, 4, "", 1)), Err(Mistake::NoRoom));
        assert_eq!(counter.coins(), 100);
    }

    #[test]
    fn somebody_has_to_think_it_over() {
        let now = Instant::now();
        let after = |millis| now + Duration::from_millis(millis);
        let mut counter = counter(Keeps::Furniture, 1, now);
        counter.put(offer(1, 4, "", 0));
        counter.put(offer(2, 4, "", 0));
        assert_eq!(counter.confirm(now), Err(Refusal::NotAgreed));
        counter.agree(now);
        counter.agree(after(2_000));
        assert_eq!(counter.confirm(after(2_499)), Err(Refusal::TooFast));
        assert_eq!(counter.confirm(after(2_500)), Ok(()));
        assert_eq!(counter.confirm(now + TIME), Err(Refusal::TooLate));

        let (goes_in, left) = counter.split();
        assert_eq!((goes_in.len(), left.len()), (1, 1));

        assert_eq!(counter.take_back(&[ItemId::new(9)]).len(), 0);
        assert!(!counter.is_open());
        assert_eq!(counter.take_back(&[ItemId::new(1)]).len(), 1);
        assert_eq!(counter.confirm(after(2_500)), Err(Refusal::NotAgreed));
    }
}
