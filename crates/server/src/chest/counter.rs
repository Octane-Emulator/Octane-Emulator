//! What somebody puts before chests, be it to have it put in or because a contract asks for it.
//!
//! They put it on the counter, agree to it, and say so once more a moment later. Only then does it go in. Until then it is
//! theirs, but can go nowhere else.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use polaris_game::furniture::Mount;
use polaris_game::furniture::chest::{Chest, Keeps, Refusal};
use polaris_game::furniture::wired::contract::{Bargain, Offered, Proposal, Repeats, Tally};
use polaris_game::{Due, Item, ItemId, Ongoing, VisitId};

use crate::furniture::Article;

/// How much there can be on a counter.
pub const MOST_OFFERED: usize = 1_500;

/// Of how many kinds.
const MOST_KINDS: usize = 9;

/// The article that every poster is a copy of.
const POSTER: &str = "poster";

/// How long somebody has to fill a chest.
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
    /// Everything that a contract asks for is there.
    Enough,
    /// A contract does not ask for it, or not for so much.
    NotAsked,
    /// The chests do not have what a contract gives for it.
    NothingForIt,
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
            Self::Enough => 4,
            Self::NotAsked => 5,
            Self::NothingForIt => 6,
            Self::NoRoom => 9,
        }
    }

    /// Whether whatever else they put there goes the same way.
    #[must_use]
    pub const fn is_final(self) -> bool {
        matches!(self, Self::TooMuch | Self::NoRoom | Self::Enough)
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
        } else if definition.mount == Mount::Wall && definition.name == POSTER {
            Kind::Like(definition.id, item.state.clone())
        } else {
            Kind::Like(definition.id, String::new())
        };
        Self { item, coins, kind }
    }

    /// What a contract sees in it.
    #[must_use]
    pub fn offered(&self) -> Offered {
        let definition = &self.item.definition;
        let is_wall = definition.mount == Mount::Wall;
        let is_poster = is_wall && definition.name == POSTER;
        Offered {
            is_wall,
            article: definition.id,
            poster: if is_poster {
                self.item.state.clone()
            } else {
                String::new()
            },
            coins: self.coins,
        }
    }
}

/// What a counter is for.
#[derive(Debug, Clone)]
pub enum Aim {
    /// All that is on it goes into a chest, which is somebody's.
    Fill(Arc<Chest>, i32),
    /// Somebody deals by a contract, on a visit to a room.
    Deal(VisitId, Box<Proposal>),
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
    /// What it is for.
    pub aim: Aim,
    /// What is on it.
    pub offers: Vec<Offer>,
    /// Of which kinds.
    kinds: HashSet<Kind>,
    /// Since when they stand there, in seconds since 1970.
    pub since: i64,
    /// Until when they have time, if there is an end to it.
    pub lapses_at: Option<Instant>,
    /// When they agreed to what is on it, if they do.
    agreed_at: Option<Instant>,
}

/// Whether a piece of furniture may go into a chest at all: somebody could trade it, and it holds nothing itself.
#[must_use]
pub fn is_kept(item: &Item, article: &Article) -> bool {
    item.rented_for < 0 && article.is_tradable && article.is_storable && item.chest.is_none()
}

impl Counter {
    /// An empty one before a chest.
    #[must_use]
    pub fn new((user, name): (i32, String), room: i32, chest: Arc<Chest>, now: Instant) -> Self {
        let owner = chest.stands().map_or(0, |spot| spot.owner);
        Self {
            user,
            name,
            room,
            aim: Aim::Fill(chest, owner),
            offers: Vec::new(),
            kinds: HashSet::new(),
            since: 0,
            lapses_at: now.checked_add(TIME),
            agreed_at: None,
        }
    }

    /// An empty one for somebody who is to deal by a contract.
    #[must_use]
    pub fn dealing(
        (user, name): (i32, String),
        (room, visit): (i32, VisitId),
        proposal: Box<Proposal>,
        now: Instant,
    ) -> Self {
        let time = proposal
            .seconds
            .map(|time| Duration::from_secs(time.into()));
        Self {
            user,
            name,
            room,
            lapses_at: time.and_then(|time| now.checked_add(time)),
            aim: Aim::Deal(visit, proposal),
            offers: Vec::new(),
            kinds: HashSet::new(),
            since: 0,
            agreed_at: None,
        }
    }

    /// By what somebody deals, if it is for that, and on which visit.
    #[must_use]
    pub const fn deal(&self) -> Option<(VisitId, &Proposal)> {
        match &self.aim {
            Aim::Deal(visit, proposal) => Some((*visit, proposal)),
            Aim::Fill(..) => None,
        }
    }

    /// What they give and get, if there is anything that they have to give.
    fn bargain(&self) -> Option<&Bargain> {
        self.deal()?.1.bargain.as_ref()
    }

    /// Whether it is for coins.
    #[must_use]
    pub fn is_for_coins(&self) -> bool {
        matches!(&self.aim, Aim::Fill(chest, _) if chest.size.keeps == Keeps::Coins)
    }

    /// Everything that can be put on it at most, if a contract says so.
    #[must_use]
    pub fn asked(&self) -> Option<Bargain> {
        let (_, proposal) = self.deal()?;
        let bargain = proposal.bargain.as_ref()?;
        Some(bargain.times(proposal.times.most()))
    }

    fn offered(&self) -> Vec<Offered> {
        self.offers.iter().map(Offer::offered).collect()
    }

    /// How much of that is on it.
    #[must_use]
    pub fn tally<'a>(&self, asked: &'a Bargain) -> Tally<'a> {
        let mut tally = Tally::of(asked);
        for offered in self.offered() {
            tally.add(&offered);
        }
        tally
    }

    /// How many times what a contract asks for is there.
    fn times_there(&self) -> i32 {
        let Some((_, proposal)) = self.deal() else {
            return 0;
        };
        let Some(bargain) = &proposal.bargain else {
            return 0;
        };
        let most = proposal.times.most();
        match proposal.times.repeats() {
            Repeats::Any => bargain.exactly(most, &self.offered()),
            Repeats::Once | Repeats::Fixed => bargain.covered(most, &self.offered()),
        }
    }

    /// How many times they have what a contract gives, if they mean it.
    #[must_use]
    pub fn times(&self) -> i32 {
        match self.deal() {
            Some((_, proposal)) if proposal.times.repeats() == Repeats::Any => {
                self.times_there().max(1)
            }
            Some((_, proposal)) => proposal.times.most(),
            None => 1,
        }
    }

    /// What they get for it.
    #[must_use]
    pub fn due(&self) -> Due {
        let bargain = self.bargain().map(|bargain| bargain.times(self.times()));
        bargain.map_or_else(Due::default, |bargain| Due::of(&bargain.returns))
    }

    /// Whether they can agree to what is on it, as far as that goes.
    #[must_use]
    pub fn is_enough(&self) -> bool {
        let Some(bargain) = self.bargain() else {
            return !self.offers.is_empty();
        };
        self.tally(&bargain.times(self.times())).is_exact()
    }

    /// How many times a client says that it is enough.
    #[must_use]
    pub fn times_shown(&self, is_enough: bool) -> i32 {
        match self.deal() {
            Some((_, proposal))
                if proposal.bargain.is_some() && proposal.times.repeats() != Repeats::Once =>
            {
                self.times_there()
            }
            _ => is_enough.into(),
        }
    }

    /// The chests by which they deal, as far as they can be used now, and whose each is.
    #[must_use]
    pub fn usable(&self) -> Vec<(Arc<Chest>, i32)> {
        let Some((_, proposal)) = self.deal() else {
            return Vec::new();
        };
        let chests = proposal.chests.iter().filter_map(|chest| {
            let spot = chest.stands().filter(|spot| spot.room == self.room)?;
            let is_usable = chest.answers_wired() && !chest.is_locked();
            is_usable.then(|| (Arc::clone(chest), spot.owner))
        });
        chests.collect()
    }

    /// Whether the chests have what they get for it.
    #[must_use]
    pub fn is_covered(&self) -> bool {
        let chests = self.usable();
        let chests = chests.iter().map(|(chest, _)| chest);
        self.bargain().is_none() || self.due().is_in(chests)
    }

    /// What somebody deals by, for the rooms.
    #[must_use]
    pub fn ongoing(&self) -> Ongoing {
        Ongoing {
            contract: self
                .deal()
                .map_or(0, |(_, proposal)| proposal.contract.get()),
            since: i32::try_from(self.since).unwrap_or(i32::MAX),
            is_open: self.is_open(),
            can_agree: self.is_enough() && self.is_covered(),
            times: self.times(),
        }
    }

    /// How many coins all that is on it is worth.
    #[must_use]
    pub fn coins(&self) -> i32 {
        let coins = self.offers.iter().map(|offer| offer.coins);
        coins.fold(0, i32::saturating_add)
    }

    /// Whether something can go on it as well. `tally` is how much is on it of what a contract asks for, if it is for that.
    ///
    /// # Errors
    ///
    /// Why it cannot.
    pub fn takes(&self, offer: &Offer, tally: Option<&Tally<'_>>) -> Result<(), Mistake> {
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
        if let Aim::Fill(chest, _) = &self.aim {
            let amount = if is_for_coins {
                self.coins().saturating_add(offer.coins)
            } else {
                i32::try_from(self.offers.len().saturating_add(1)).unwrap_or(i32::MAX)
            };
            if amount > chest.space() {
                return Err(Mistake::NoRoom);
            }
        }
        match tally {
            Some(tally) if tally.is_exact() => Err(Mistake::Enough),
            Some(tally) if !tally.takes(&offer.offered()) => Err(Mistake::NotAsked),
            _ => Ok(()),
        }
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

    /// They agree to what is on it, if that is what is asked for.
    pub fn agree(&mut self, now: Instant) {
        if self.bargain().is_none() || self.is_enough() {
            self.agreed_at.get_or_insert(now);
        }
    }

    /// They do not agree any more.
    pub const fn disagree(&mut self) {
        self.agreed_at = None;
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
        if self.lapses_at.is_some_and(|lapses_at| now >= lapses_at) {
            return Err(Refusal::TooLate);
        }
        let chest = match &self.aim {
            Aim::Fill(chest, _) => chest,
            Aim::Deal(_, proposal) => {
                return if self.is_enough() {
                    Ok(())
                } else if proposal.bargain.is_none() {
                    Err(Refusal::Empty)
                } else {
                    Err(Refusal::TooLittle)
                };
            }
        };
        if chest.stands().is_none_or(|spot| spot.room != self.room) {
            return Err(Refusal::ChestGone);
        }
        if self.offers.is_empty() {
            return Err(Refusal::Empty);
        }
        let has_room = if self.is_for_coins() {
            self.coins() <= chest.space()
        } else {
            chest.space() > 0
        };
        if has_room { Ok(()) } else { Err(Refusal::Full) }
    }

    /// As much of what is on it as there is room for in a chest, and what is left over.
    #[must_use]
    pub fn split(&self, chest: &Chest) -> (Vec<Offer>, Vec<Offer>) {
        let mut offers = self.offers.clone();
        let room = if self.is_for_coins() {
            offers.len()
        } else {
            usize::try_from(chest.space()).unwrap_or(0)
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

    use super::{Aim, Counter, Mistake, Offer, TIME};
    use crate::sample;

    fn counter(keeps: Keeps, room: i32, now: Instant) -> Counter {
        let size = Size {
            keeps,
            is_starter: false,
        };
        let mut inside = Inside {
            stands: Some(Spot {
                room: 3,
                owner: 8,
                name: "Zoe".into(),
            }),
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
            counter.takes(&offer, None).unwrap();
            counter.put(offer);
        }
        for id in 20..22 {
            counter.put(offer(id, 0, "", 0));
        }
        assert_eq!(
            counter.takes(&offer(30, 0, "", 0), None),
            Err(Mistake::TooManyKinds)
        );
        assert_eq!(
            counter.takes(&offer(30, 4, "8", 0), None),
            Err(Mistake::TooManyKinds)
        );
        assert_eq!(counter.takes(&offer(30, 4, "7", 0), None), Ok(()));
    }

    #[test]
    fn there_is_room_for_so_many_coins() {
        let mut counter = counter(Keeps::Coins, 100, Instant::now());
        assert_eq!(
            counter.takes(&offer(1, 4, "", 0), None),
            Err(Mistake::Unfit)
        );
        for id in 1..3 {
            let offer = offer(id, 4, "", 50);
            counter.takes(&offer, None).unwrap();
            counter.put(offer);
        }
        assert_eq!(
            counter.takes(&offer(3, 4, "", 1), None),
            Err(Mistake::NoRoom)
        );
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

        let Aim::Fill(chest, _) = counter.aim.clone() else {
            return;
        };
        let (goes_in, left) = counter.split(&chest);
        assert_eq!((goes_in.len(), left.len()), (1, 1));

        assert_eq!(counter.take_back(&[ItemId::new(9)]).len(), 0);
        assert!(!counter.is_open());
        assert_eq!(counter.take_back(&[ItemId::new(1)]).len(), 1);
        assert_eq!(counter.confirm(after(2_500)), Err(Refusal::NotAgreed));
    }
}
