//! What somebody has with them, as far as a room asks for it.

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::furniture::wired::{Boon, is_same};

const CREDITS: i32 = -1;
const DUCKETS: i32 = 0;
const DIAMONDS: i32 = 5;

/// What somebody has that bots can tell them and boxes can ask for. The hotel keeps it, whichever room they are in.
///
/// What a room has had them given counts as theirs from that moment on, though it takes the hotel a while to give it:
/// whatever a box asks next goes by it.
#[derive(Debug)]
pub struct Pocket {
    /// The currency that is meant by points, by its number.
    points: i32,
    /// The one that is called diamonds.
    diamonds: i32,
    /// The one that the rare thing at the front of the hotel is for.
    rare: i32,
    kept: RwLock<Kept>,
}

#[derive(Debug, Default)]
struct Kept {
    /// How much they have of each currency, by its number.
    money: BTreeMap<i32, Much>,
    /// How many pieces of furniture they have in no room, by the number of the kind, once that is known.
    furniture: Option<BTreeMap<i32, usize>>,
    /// Their badges.
    badges: Vec<Pinned>,
    /// The badges they are being given, and those that are being taken from them.
    on_their_way: Vec<(String, Way)>,
    trading: Trading,
    /// What they are dealing by, if they are.
    deal: Option<Ongoing>,
    /// How many gifts out of chests are on their way to them.
    gifts: u8,
}

/// How many gifts out of chests somebody can have on their way. What gives them more, faster than the database can answer, does
/// nothing.
const MOST_GIFTS: u8 = 32;

/// A gift out of chests on its way to somebody, until this and every copy of it is gone.
#[derive(Debug, Clone)]
pub struct Coming(Arc<OnItsWay>);

/// What says that one is.
#[derive(Debug)]
struct OnItsWay(Arc<Pocket>);

impl PartialEq for Coming {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Drop for OnItsWay {
    fn drop(&mut self) {
        let gifts = &mut self.0.kept_mut().gifts;
        *gifts = gifts.saturating_sub(1);
    }
}

/// What somebody is dealing by, or what they are putting into a chest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ongoing {
    /// The number of the contract, or zero if there is none.
    pub contract: i32,
    /// Since when, in seconds since 1970.
    pub since: i32,
    /// Whether they may still offer something else, as they have not agreed.
    pub is_open: bool,
    /// Whether they can agree.
    pub can_agree: bool,
    /// How many times they would have it.
    pub times: i32,
}

/// Whether somebody may trade.
#[derive(Debug, Clone, Copy)]
struct Trading {
    /// Whether staff let them.
    is_allowed: bool,
    /// Whether they have earned it, or do not have to.
    is_earned: bool,
}

impl Default for Trading {
    fn default() -> Self {
        Self {
            is_allowed: true,
            is_earned: true,
        }
    }
}

/// How much somebody has of a currency.
#[derive(Debug, Clone, Copy, Default)]
struct Much {
    has: i32,
    /// How much more they are being given.
    gets: i64,
}

/// What is becoming of a badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    Given,
    Taken,
}

/// A badge somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinned {
    /// Its code.
    pub code: String,
    /// Whether they wear it.
    pub is_worn: bool,
}

impl Default for Pocket {
    fn default() -> Self {
        Self::new(DUCKETS, DIAMONDS)
    }
}

impl Pocket {
    /// An empty one. These are the currencies that are meant by points and by diamonds.
    #[must_use]
    pub fn new(points: i32, diamonds: i32) -> Self {
        Self {
            points,
            diamonds,
            rare: DIAMONDS,
            kept: RwLock::default(),
        }
    }

    /// The same where the rare thing at the front of the hotel is for another currency.
    #[must_use]
    pub fn with_rare(self, rare: i32) -> Self {
        Self { rare, ..self }
    }

    /// They have so much of a currency now.
    pub fn count(&self, currency: i32, amount: i32) {
        self.kept_mut().money.entry(currency).or_default().has = amount;
    }

    /// They have this furniture now, by the number of its kind, and nothing else.
    pub fn stock(&self, furniture: impl IntoIterator<Item = i32>) {
        let mut stocked = BTreeMap::new();
        for kind in furniture {
            *stocked.entry(kind).or_default() += 1;
        }
        self.kept_mut().furniture = Some(stocked);
    }

    /// They have one more piece of furniture of a kind.
    pub fn put_in(&self, kind: i32) {
        if let Some(furniture) = &mut self.kept_mut().furniture {
            *furniture.entry(kind).or_default() += 1;
        }
    }

    /// They have one less.
    pub fn take_out(&self, kind: i32) {
        let mut kept = self.kept_mut();
        if let Some(furniture) = &mut kept.furniture
            && let Some(count) = furniture.get_mut(&kind)
        {
            *count = count.saturating_sub(1);
            if *count == 0 {
                furniture.remove(&kind);
            }
        }
    }

    /// Whether they may trade, or be given anything out of chests.
    pub fn may_trade(&self) -> bool {
        let trading = self.kept().trading;
        trading.is_allowed && trading.is_earned
    }

    /// Staff let them trade, or do not.
    pub fn let_trade(&self, is_allowed: bool) {
        self.kept_mut().trading.is_allowed = is_allowed;
    }

    /// They have earned the right to trade, or have not and would have to.
    pub fn earn_trading(&self, is_earned: bool) {
        self.kept_mut().trading.is_earned = is_earned;
    }

    /// They are to get something out of chests. `None` if there is so much on its way that they get nothing more for now.
    pub(super) fn expect_gift(self: &Arc<Self>) -> Option<Coming> {
        let gifts = &mut self.kept_mut().gifts;
        if *gifts >= MOST_GIFTS {
            return None;
        }
        *gifts = gifts.saturating_add(1);
        Some(Coming(Arc::new(OnItsWay(Arc::clone(self)))))
    }

    /// What they are dealing by.
    pub fn deal(&self) -> Option<Ongoing> {
        self.kept().deal
    }

    /// They are dealing by this now, or by nothing.
    pub fn deal_by(&self, deal: Option<Ongoing>) {
        self.kept_mut().deal = deal;
    }

    /// They have these badges now, and no others.
    pub fn pin(&self, badges: Vec<Pinned>) {
        self.kept_mut().badges = badges;
    }

    /// They are to be given something, or to lose it. Says whether that makes any difference.
    pub(super) fn expect(&self, boon: &Boon) -> bool {
        let (code, way) = match boon {
            Boon::Badge(code) => (code, Way::Given),
            Boon::BadgeLost(code) => (code, Way::Taken),
            Boon::Respect(amount) | Boon::Score(amount) | Boon::Fame(amount) => {
                return *amount > 0;
            }
            Boon::Credits(amount) => return self.expect_money(CREDITS, *amount),
            Boon::Duckets(amount) => return self.expect_money(DUCKETS, *amount),
            Boon::Diamonds(amount) => return self.expect_money(self.diamonds, *amount),
            Boon::Rare(amount) => return self.expect_money(self.rare, *amount),
            Boon::Points { of, amount } => return self.expect_money(*of, *amount),
        };
        let mut kept = self.kept_mut();
        let makes_a_difference = kept.badge(code).is_some() != (way == Way::Given);
        if makes_a_difference {
            kept.forget(code);
            kept.on_their_way.push((code.clone(), way));
        }
        makes_a_difference
    }

    /// They are being given so much money. Says whether that is any.
    pub fn expect_money(&self, currency: i32, amount: i32) -> bool {
        if amount > 0 {
            let mut kept = self.kept_mut();
            let much = kept.money.entry(currency).or_default();
            much.gets = much.gets.saturating_add(amount.into());
        }
        amount > 0
    }

    /// Money they were to be given is theirs by now, or never will be. If anybody knows, this is how much they have then.
    pub fn settle_money(&self, currency: i32, amount: i32, has: Option<i32>) {
        let mut kept = self.kept_mut();
        let much = kept.money.entry(currency).or_default();
        much.gets = much.gets.saturating_sub(amount.into()).max(0);
        much.has = has.unwrap_or(much.has);
    }

    /// They are being given a badge, or lose it.
    pub fn expect_badge(&self, code: &str, is_given: bool) {
        let way = if is_given { Way::Given } else { Way::Taken };
        let mut kept = self.kept_mut();
        kept.forget(code);
        kept.on_their_way.push((code.to_owned(), way));
    }

    /// Nothing is becoming of a badge any more.
    pub fn settle_badge(&self, code: &str) {
        self.kept_mut().forget(code);
    }

    /// How many credits they have.
    #[must_use]
    pub fn credits(&self) -> i32 {
        self.much(CREDITS)
    }

    /// How many duckets.
    #[must_use]
    pub fn duckets(&self) -> i32 {
        self.much(DUCKETS)
    }

    /// How many diamonds.
    #[must_use]
    pub fn diamonds(&self) -> i32 {
        self.much(self.diamonds)
    }

    /// How much of what the hotel gives people first of all.
    #[must_use]
    pub fn points(&self) -> i32 {
        self.much(self.points)
    }

    fn much(&self, currency: i32) -> i32 {
        let much = self.kept().money.get(&currency).copied();
        let much = much.unwrap_or_default();
        i32::try_from(i64::from(much.has).saturating_add(much.gets)).unwrap_or(i32::MAX)
    }

    /// How many pieces of furniture they have in no room, if that is known.
    #[must_use]
    pub fn furniture(&self) -> Option<usize> {
        let kept = self.kept();
        kept.furniture.as_ref().map(|kinds| kinds.values().sum())
    }

    /// Whether they have any of a kind, if that is known.
    #[must_use]
    pub fn holds(&self, kind: i32) -> Option<bool> {
        let kept = self.kept();
        kept.furniture
            .as_ref()
            .map(|kinds| kinds.contains_key(&kind))
    }

    /// Whether they have a badge, and wear it if they have to.
    #[must_use]
    pub fn has_badge(&self, code: &str, is_worn: bool) -> bool {
        let kept = self.kept();
        kept.badge(code)
            .is_some_and(|badge_is_worn| badge_is_worn || !is_worn)
    }

    // Nothing panics while it holds this, and it would be whole if anything did.
    fn kept(&self) -> RwLockReadGuard<'_, Kept> {
        self.kept.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn kept_mut(&self) -> RwLockWriteGuard<'_, Kept> {
        self.kept.write().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Kept {
    /// Goes by what they have of this badge, and not by what was to become of it.
    fn forget(&mut self, code: &str) {
        self.on_their_way.retain(|(other, _)| !is_same(other, code));
    }

    /// Whether they wear a badge, or `None` if they do not have it.
    fn badge(&self, code: &str) -> Option<bool> {
        let mut coming = self.on_their_way.iter();
        match coming.find(|(other, _)| is_same(other, code)) {
            // One that is new is not worn.
            Some((_, Way::Given)) => Some(false),
            Some((_, Way::Taken)) => None,
            None => {
                let mut badges = self.badges.iter();
                let badge = badges.find(|badge| is_same(&badge.code, code))?;
                Some(badge.is_worn)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Pinned, Pocket};
    use crate::furniture::wired::Boon;

    #[test]
    fn a_pocket_knows_how_much_there_is_of_each_kind() {
        let pocket = Pocket::default();
        pocket.put_in(7);
        assert_eq!((pocket.furniture(), pocket.holds(7)), (None, None));
        pocket.stock([7, 8, 7]);
        assert_eq!(pocket.furniture(), Some(3));
        pocket.take_out(7);
        assert_eq!(pocket.holds(7), Some(true));
        pocket.take_out(7);
        pocket.take_out(7);
        assert_eq!(pocket.holds(7), Some(false));
        pocket.put_in(9);
        assert_eq!((pocket.furniture(), pocket.holds(9)), (Some(2), Some(true)));
    }

    fn pinned(code: &str, is_worn: bool) -> Pinned {
        Pinned {
            code: code.to_owned(),
            is_worn,
        }
    }

    #[test]
    fn a_badge_may_have_to_be_worn() {
        let pocket = Pocket::default();
        pocket.pin(vec![pinned("ACH_1", false), pinned("ADM", true)]);
        assert!(pocket.has_badge("adm", true));
        assert!(pocket.has_badge("ach_1", false));
        assert!(!pocket.has_badge("ACH_1", true));
    }

    #[test]
    fn money_counts_before_it_is_there() {
        let pocket = Pocket::new(103, 7);
        pocket.count(7, 10);
        assert!(pocket.expect(&Boon::Diamonds(5)));
        assert!(pocket.expect(&Boon::Points { of: 103, amount: 4 }));
        assert!(!pocket.expect(&Boon::Credits(0)));
        assert_eq!((pocket.diamonds(), pocket.points()), (15, 4));
        pocket.settle_money(7, 5, Some(15));
        pocket.settle_money(103, 4, None);
        assert_eq!((pocket.diamonds(), pocket.points()), (15, 0));
    }

    #[test]
    fn a_badge_that_is_taken_can_be_given_back_at_once() {
        let pocket = Pocket::default();
        let (given, taken) = (Boon::Badge("ADM".into()), Boon::BadgeLost("adm".into()));
        pocket.pin(vec![pinned("ADM", true)]);
        assert!(!pocket.expect(&given), "they have it");
        assert!(pocket.expect(&taken));
        assert!(!pocket.has_badge("ADM", false));
        assert!(!pocket.expect(&taken));
        assert!(pocket.expect(&given));
        assert!(pocket.has_badge("ADM", false) && !pocket.has_badge("ADM", true));

        pocket.pin(Vec::new());
        assert!(pocket.has_badge("ADM", false));
        pocket.settle_badge("adm");
        assert!(!pocket.has_badge("ADM", false));
    }
}
