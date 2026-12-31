//! The marketplace: furniture people sell each other for credits, and collectibles they sell for emeralds.
//!
//! What somebody puts up for sale is nobody's until it is sold or taken back, and the buyer pays a hundredth more than the
//! seller asks. What it is sold for waits until the seller fetches it. A collectible costs what is asked, and its seller is
//! paid at once, less a fee.

pub mod packet;
pub(crate) mod table;

use std::collections::BTreeMap;

use octane_game::Item;
use octane_game::furniture::{Limited, Mount};
use octane_protocol::Packet;

use crate::furniture::StoredItem;
use crate::purse::{Booked, Currency};

/// For how many seconds something is for sale.
pub const WINDOW: i64 = 172_800;
/// The most anybody may ask for something.
pub const DEAREST: i32 = 1_000_000_000;
/// How many days back sales are shown.
pub const HISTORY: i32 = 30;
/// Over how many days the average price is.
pub(crate) const RECENT: i32 = 7;

/// What everything that is a collectible is called at first.
const COLLECTIBLE: &str = "nft_";

/// Whether furniture of this name is a collectible.
#[must_use]
pub fn is_collectible(name: &str) -> bool {
    name.starts_with(COLLECTIBLE)
}

/// Whether anybody may ask this for something.
#[must_use]
pub fn is_price(price: i32) -> bool {
    (1..=DEAREST).contains(&price)
}

/// What the buyer pays for something that the seller asks this for: a hundredth more, rounded up.
#[must_use]
pub const fn with_commission(price: i32) -> i32 {
    // Rounded up towards more, as is right for less than nothing too.
    let hundredth = price.div_euclid(100);
    let rest = if price.rem_euclid(100) == 0 { 0 } else { 1 };
    price.saturating_add(hundredth).saturating_add(rest)
}

/// What is settled about the marketplace.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own, and named after what it does"
)]
pub struct MarketCare {
    /// Whether there is one.
    pub is_open: bool,
    /// What is paid with, but for collectibles.
    pub currency: Currency,
    /// Whether putting something up for sale costs a token.
    pub takes_tokens: bool,
    /// How many credits a batch of tokens costs.
    pub token_price: i32,
    /// How many are in it.
    pub token_batch: i32,
    /// Whether something can be offered to one person alone.
    pub has_private_offers: bool,
    /// Whether that has to be a friend.
    pub only_to_friends: bool,
    /// What is settled about collectibles.
    pub collectibles: CollectibleCare,
}

impl Default for MarketCare {
    fn default() -> Self {
        Self {
            is_open: false,
            currency: Currency::CREDITS,
            takes_tokens: false,
            token_price: 1,
            token_batch: 5,
            has_private_offers: false,
            only_to_friends: true,
            collectibles: CollectibleCare::default(),
        }
    }
}

impl MarketCare {
    /// Whether collectibles can be bought and sold.
    #[must_use]
    pub const fn has_collectibles(&self) -> bool {
        self.is_open && self.collectibles.is_on
    }
}

/// What is settled about collectibles for sale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollectibleCare {
    /// Whether they are, where there is a marketplace.
    pub is_on: bool,
    /// The least and the most that may be asked for one.
    pub prices: (i32, i32),
    /// For how many minutes one is for sale.
    pub minutes: i32,
    /// How many one person may have for sale at a time.
    pub most: i32,
    /// How many hundredths of the price the hotel keeps.
    pub fee: i32,
    /// At which price it keeps half of it on top of that, and in proportion below, or 0 when it does not.
    pub half_at: i32,
    /// What is paid with.
    pub currency: Currency,
}

impl Default for CollectibleCare {
    fn default() -> Self {
        Self::new(false, (1, 100_000), 10_080, 25, (5, 0), Currency::new(1001))
    }
}

impl CollectibleCare {
    /// These settings, brought to where they make sense.
    #[must_use]
    pub fn new(
        is_on: bool,
        (least, most): (i32, i32),
        minutes: i32,
        at_a_time: i32,
        (fee, half_at): (i32, i32),
        currency: Currency,
    ) -> Self {
        let least = least.max(1);
        Self {
            is_on,
            prices: (least, most.min(DEAREST).max(least)),
            minutes: minutes.max(1),
            most: at_a_time.max(1),
            fee: fee.clamp(0, 100),
            half_at: half_at.max(0),
            currency,
        }
    }

    /// For how many seconds one is for sale.
    #[must_use]
    pub fn window(&self) -> i64 {
        i64::from(self.minutes)
            .saturating_mul(60)
            .min(i64::from(i32::MAX))
    }

    /// Whether this may be asked for one.
    #[must_use]
    pub fn is_price(&self, price: i32) -> bool {
        (self.prices.0..=self.prices.1).contains(&price)
    }

    /// How much of a price the seller gets.
    #[must_use]
    pub fn payout(&self, price: i32) -> i32 {
        if price <= 0 {
            return price;
        }
        let mut rate = f64::from(self.fee) / 100.0;
        if self.half_at > 0 {
            rate += 0.5 * f64::from(price) / f64::from(self.half_at);
        }
        // To a thousandth first, so that what is a whole number but for how numbers are kept stays one.
        let thousandths = (1000.0 * (f64::from(price) * rate) + 0.5).floor();
        let fee = (thousandths / 1000.0).ceil().clamp(0.0, f64::from(price));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "it is a whole number between nothing and the price"
        )]
        let fee = fee as i32;
        price.saturating_sub(fee)
    }
}

/// How far an offer has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// It can be bought.
    Open,
    /// It has been.
    Sold,
    /// Nobody has bought it in time.
    Closed,
}

impl State {
    /// The one of this number. Any there is not is closed.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Open,
            2 => Self::Sold,
            _ => Self::Closed,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Open => 1,
            Self::Sold => 2,
            Self::Closed => 3,
        }
    }
}

/// What is for sale, as far as the client is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ware {
    /// What it looks like.
    pub sprite: i32,
    /// Whether it hangs on a wall.
    pub is_on_wall: bool,
    /// What the furniture is called.
    pub name: String,
    /// Which copy of a limited edition it is, if it is one.
    pub limited: Option<Limited>,
    /// Which poster it is, if it is one.
    pub poster: String,
    /// Whether it is sold as a collectible.
    pub is_collectible: bool,
}

impl Ware {
    /// What a copy is as something for sale.
    #[must_use]
    pub fn of(item: &Item, is_collectible: bool) -> Self {
        let definition = &item.definition;
        let is_poster = definition.name.eq_ignore_ascii_case("poster");
        Self {
            sprite: definition.sprite,
            is_on_wall: definition.mount == Mount::Wall,
            name: definition.name.clone(),
            limited: item.limited.filter(|limited| limited.number > 0),
            poster: if is_poster {
                item.state.clone()
            } else {
                String::new()
            },
            is_collectible,
        }
    }

    /// What is left of furniture that was sold and is no longer there: nobody can say what it was.
    #[must_use]
    pub const fn gone() -> Self {
        Self {
            sprite: 0,
            is_on_wall: false,
            name: String::new(),
            limited: None,
            poster: String::new(),
            is_collectible: false,
        }
    }

    /// Whether it is no longer there.
    #[must_use]
    pub const fn is_gone(&self) -> bool {
        self.name.is_empty()
    }

    /// What the buyer pays for it who is asked for this.
    #[must_use]
    pub const fn for_buyer(&self, price: i32) -> i32 {
        if self.is_collectible {
            price
        } else {
            with_commission(price)
        }
    }
}

/// Something somebody has put up for sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// Its number.
    pub id: i32,
    /// What it is.
    pub ware: Ware,
    /// What they ask for it.
    pub price: i32,
    /// How far it has got.
    pub state: State,
    /// Since when it is for sale, in seconds since 1970.
    pub posted: i64,
    /// When it was sold, in seconds since 1970, or 0.
    pub sold: i64,
}

impl Offer {
    /// Whether it is sold, and the seller is still to be paid for it.
    pub(crate) const fn is_owed(&self) -> bool {
        matches!(self.state, State::Sold) && !self.ware.is_collectible
    }

    /// How many seconds it can still be bought.
    #[must_use]
    pub fn seconds_left(&self, care: &MarketCare, now: i64) -> i64 {
        self.over_at(care).saturating_sub(now)
    }

    /// When nobody can buy it any more, in seconds since 1970.
    #[must_use]
    pub fn over_at(&self, care: &MarketCare) -> i64 {
        let window = if self.ware.is_collectible {
            care.collectibles.window()
        } else {
            WINDOW
        };
        self.posted.saturating_add(window)
    }
}

/// Everything somebody has put up for sale and has not been paid for.
#[derive(Debug, Default)]
pub(crate) struct Stall {
    offers: BTreeMap<i32, Offer>,
    /// Those the database is busy with, which are taken back or paid for.
    busy: Vec<i32>,
    is_read: bool,
    is_awaited: bool,
    is_lost: bool,
}

impl Stall {
    /// This is what they have in it. Says whether somebody is waiting to see that.
    pub(crate) fn fill(&mut self, offers: Vec<Offer>) -> bool {
        self.offers = offers.into_iter().map(|offer| (offer.id, offer)).collect();
        self.is_read = true;
        std::mem::take(&mut self.is_awaited)
    }

    /// It could not be read what is in it.
    pub(crate) const fn lose(&mut self) {
        self.is_lost = !self.is_read;
    }

    /// Whether it is to be read once more. It says so once.
    pub(crate) const fn is_to_be_read_again(&mut self) -> bool {
        std::mem::replace(&mut self.is_lost, false)
    }

    /// Everything in it, or `None` when that is not known yet. It is asked for then.
    pub(crate) fn list(&mut self, care: &MarketCare, now: i64) -> Option<Vec<&Offer>> {
        if !self.is_read {
            self.is_awaited = true;
            return None;
        }
        for offer in self.offers.values_mut() {
            if offer.state == State::Open && offer.seconds_left(care, now) <= 0 {
                offer.state = State::Closed;
            }
        }
        Some(self.offers.values().collect())
    }

    /// There is something new in it.
    pub(crate) fn add(&mut self, offer: Offer) {
        // What is still to be read has it already.
        if self.is_read {
            self.offers.insert(offer.id, offer);
        }
    }

    /// Something in it is sold.
    pub(crate) fn sell(&mut self, offer: i32, at: i64) {
        if let Some(offer) = self.offers.get_mut(&offer) {
            (offer.state, offer.sold) = (State::Sold, at);
        }
    }

    /// Takes these out of it, for the database to be asked about them. Leaves those it is busy with.
    pub(crate) fn hold(&mut self, which: impl Fn(&Offer) -> bool) -> Vec<Offer> {
        let free = self.offers.values().filter(|&offer| which(offer));
        let held: Vec<Offer> = free
            .filter(|offer| !self.busy.contains(&offer.id))
            .cloned()
            .collect();
        self.busy.extend(held.iter().map(|offer| offer.id));
        held
    }

    /// What they have sold and can be paid for now that they have this much, and how much that is. The rest waits: nobody can
    /// have more than can be counted. Leaves out those it is busy with.
    pub(crate) fn owed(&self, has: i32) -> (Vec<i32>, i32) {
        let room = i32::MAX.saturating_sub(has.max(0));
        let (mut owed, mut sum) = (Vec::new(), 0_i32);
        for offer in self.offers.values().filter(|offer| offer.is_owed()) {
            let with_it = sum.checked_add(offer.price).filter(|&sum| sum <= room);
            let Some(with_it) = with_it.filter(|_| offer.price >= 0) else {
                continue;
            };
            if !self.busy.contains(&offer.id) {
                owed.push(offer.id);
                sum = with_it;
            }
        }
        (owed, sum)
    }

    /// How much these are, taken together. One for less than nothing makes it nothing.
    pub(crate) fn price_of(&self, offers: &[i32]) -> i32 {
        let prices = offers.iter().filter_map(|offer| self.offers.get(offer));
        let price: Option<i64> = prices
            .map(|offer| (offer.price >= 0).then(|| i64::from(offer.price)))
            .sum();
        price
            .and_then(|price| i32::try_from(price).ok())
            .unwrap_or(0)
    }

    /// The database is done with one, which is gone for good or is not.
    pub(crate) fn release(&mut self, offer: i32, is_gone: bool) {
        self.busy.retain(|&busy| busy != offer);
        if is_gone {
            self.offers.remove(&offer);
        }
    }

    /// Forgets the collectibles that are sold, which have been paid for.
    pub(crate) fn forget_sold_collectibles(&mut self) {
        self.offers
            .retain(|_, offer| !(offer.ware.is_collectible && offer.state == State::Sold));
    }
}

/// In which order offers are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Order {
    /// The dearest first.
    #[default]
    Dearest,
    /// The cheapest first.
    Cheapest,
    /// What was bought most today first.
    MostSold,
    /// What was bought least today first.
    LeastSold,
    /// What there are most of first.
    MostOffered,
    /// What there are fewest of first.
    FewestOffered,
}

/// Which of the two sorts are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Source {
    /// Both.
    All,
    /// Only collectibles.
    Collectibles,
    /// Only what is no collectible.
    Furniture,
}

/// What somebody looks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    /// The least the buyer wants to pay, or nothing or less when that is all the same.
    pub least: i32,
    /// The most, in the same way.
    pub most: i32,
    /// What it is called.
    pub text: String,
    /// In which order.
    pub order: Order,
    /// Whether all copies of a limited edition are shown as one.
    pub combines: bool,
    /// Which of the two sorts.
    pub source: Source,
}

impl Search {
    /// What sets apart the answer to a search for nothing in particular. `None` is one for something.
    #[must_use]
    pub fn key(&self) -> Option<(Order, bool, Source)> {
        let is_plain = self.least == -1 && self.most == -1 && self.text.is_empty();
        is_plain.then_some((self.order, self.combines, self.source))
    }
}

/// Everything of one sort that is for sale, by the cheapest of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lot {
    /// The number of the cheapest offer.
    pub offer: i32,
    /// What it is.
    pub ware: Ware,
    /// What is asked for it.
    pub price: i32,
    /// What was asked on average for those that were sold lately, or 0.
    pub average: i32,
    /// How many there are.
    pub count: i32,
}

/// How something has sold on one day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Day {
    /// How many days ago.
    pub ago: i32,
    /// The average price.
    pub average: i32,
    /// How many.
    pub sold: i32,
}

/// How something sells.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Stats {
    /// What was asked on average for those that were sold lately, or 0.
    pub average: i32,
    /// How many there are for sale.
    pub count: i32,
    /// The cheapest of them, or 0.
    pub lowest: i32,
    /// How it sold, day by day.
    pub days: Vec<Day>,
}

impl Stats {
    /// What to ask for one.
    #[must_use]
    pub fn suggestion(&self) -> i32 {
        if self.average > 0 {
            self.average
        } else {
            self.lowest.max(0)
        }
    }
}

/// Somebody who buys something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errand {
    /// Which offer.
    pub offer: i32,
    /// Who.
    pub buyer: i32,
    /// What they have to pay with.
    pub has: i32,
    /// Of which currency.
    pub currency: Currency,
    /// When, in seconds since 1970.
    pub now: i64,
}

/// Something has been sold.
#[derive(Debug, Clone, PartialEq)]
pub struct Sale {
    /// Which offer it was.
    pub offer: i32,
    /// Who sold it.
    pub seller: i32,
    /// What it was.
    pub item: StoredItem,
    /// What the buyer has paid.
    pub price: i32,
    /// What they have left.
    pub paid: Booked,
    /// What the seller has been paid, and has now, if that was done at once.
    pub earned: Option<(i32, Booked)>,
}

/// What has come of an errand.
#[derive(Debug, Clone, PartialEq)]
pub enum Upshot {
    /// It is theirs.
    Sold(Box<Sale>),
    /// Somebody was faster, and there is no other.
    SoldOut,
    /// It is not to be had, but another one is.
    Instead {
        /// Which offer that is.
        offer: i32,
        /// What the buyer would pay for it.
        price: i32,
    },
    /// They do not have this much.
    TooDear(i32),
}

/// Somebody who buys a collectible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollectibleErrand {
    /// Which.
    pub name: String,
    /// What they expect to pay.
    pub price: i32,
    /// Who.
    pub buyer: i32,
    /// What they have to pay with.
    pub has: i32,
    /// What is settled about it.
    pub care: CollectibleCare,
    /// When, in seconds since 1970.
    pub now: i64,
}

/// What has come of that.
#[derive(Debug, Clone, PartialEq)]
pub enum CollectibleUpshot {
    /// It is theirs.
    Sold(Box<Sale>),
    /// There is none.
    SoldOut,
    /// There is only their own.
    Own,
    /// The cheapest costs more than they expect: which offer that is, and what it costs.
    Dearer(i32, i32),
    /// They do not have as much as this offer costs.
    TooPoor(i32, i32),
    /// Collectibles are not for sale.
    Off,
    /// It cannot be.
    Failed,
}

/// Things somebody puts up for sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Posting {
    /// Who.
    pub seller: i32,
    /// What, by its numbers.
    pub items: Vec<i32>,
    /// What they ask for each.
    pub price: i32,
    /// Who alone may buy it, or 0.
    pub recipient: i32,
    /// Whether each costs a token.
    pub takes_token: bool,
    /// How many they may have for sale at once, and for how many seconds each is, for collectibles.
    pub collectible: Option<(i32, i64)>,
    /// The statues among them, whose promises are over, each with what is on it from now on if that changes.
    pub statues: Vec<(i32, Option<String>)>,
    /// When, in seconds since 1970.
    pub now: i64,
}

/// What has become of an offer somebody wants to take back.
#[derive(Debug, Clone, PartialEq)]
pub enum Recall {
    /// It is theirs again.
    Back(Box<StoredItem>),
    /// It is sold, or cannot be given back.
    Stays,
    /// There is no such offer of theirs.
    NotTheirs,
}

/// Something that is offered to one person alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrivateOffer {
    /// Its number.
    pub id: i32,
    /// What they would pay.
    pub price: i32,
    /// Whether it hangs on a wall.
    pub is_on_wall: bool,
    /// What it looks like.
    pub sprite: i32,
    /// Who offers it.
    pub seller: String,
    /// For how many minutes they still do.
    pub minutes: i32,
}

/// How many minutes something is still for sale that was put up at this time. What is begun counts.
pub(crate) fn minutes_left(posted: i64, now: i64) -> i32 {
    let left = posted.saturating_add(WINDOW).saturating_sub(now).max(0);
    let minutes = left.saturating_add(59).div_euclid(60);
    i32::try_from(minutes).unwrap_or(i32::MAX)
}

/// What the last who looked for nothing in particular were shown. It is good for a minute, unless something changes.
#[derive(Debug, Default)]
pub(crate) struct Shelf {
    lists: std::collections::HashMap<(Order, bool, Source), (i64, Packet)>,
    /// How often something has changed.
    pub(crate) version: u64,
}

impl Shelf {
    const FRESH: i64 = 60;

    /// What was shown for this lately.
    pub(crate) fn get(&self, key: (Order, bool, Source), now: i64) -> Option<Packet> {
        let (at, list) = self.lists.get(&key)?;
        (now.saturating_sub(*at) <= Self::FRESH).then(|| list.clone())
    }

    /// This is shown for it, if nothing has changed since it was looked up.
    pub(crate) fn put(&mut self, key: (Order, bool, Source), list: Packet, version: u64, now: i64) {
        if version == self.version {
            self.lists.insert(key, (now, list));
        }
    }

    /// Something has been put up for sale, sold or taken back.
    pub(crate) fn change(&mut self) {
        self.version = self.version.wrapping_add(1);
        self.lists.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::{CollectibleCare, Stall, State, WINDOW, minutes_left, with_commission};
    use crate::market::{MarketCare, Offer, Ware};
    use crate::purse::Currency;

    fn offer(id: i32, posted: i64) -> Offer {
        Offer {
            id,
            ware: Ware {
                sprite: 1,
                is_on_wall: false,
                name: "chair".to_owned(),
                limited: None,
                poster: String::new(),
                is_collectible: false,
            },
            price: 10,
            state: State::Open,
            posted,
            sold: 0,
        }
    }

    #[test]
    fn the_buyer_pays_a_hundredth_more_rounded_up() {
        let prices = [0, 1, 99, 100, 101, 1_000_000_000, i32::MAX, -1, -100].map(with_commission);
        assert_eq!(
            prices,
            [0, 2, 100, 101, 103, 1_010_000_000, i32::MAX, -1, -101]
        );
    }

    #[test]
    fn a_seller_of_a_collectible_gets_what_the_fee_leaves() {
        let care = |fee, half_at| {
            let currency = Currency::new(1001);
            CollectibleCare::new(true, (1, 1000), 1, 1, (fee, half_at), currency)
        };
        assert_eq!(care(5, 0).payout(100), 95);
        assert_eq!(care(5, 0).payout(101), 95);
        assert_eq!(care(5, 0).payout(1), 0);
        assert_eq!(care(0, 0).payout(77), 77);
        assert_eq!(care(5, 1000).payout(100), 90);
        assert_eq!(care(100, 1).payout(100), 0);
    }

    #[test]
    fn settings_are_brought_to_where_they_make_sense() {
        let currency = Currency::new(5);
        let care = CollectibleCare::new(true, (-5, -9), 0, 0, (400, -1), currency);
        assert_eq!((care.prices, care.minutes, care.most), ((1, 1), 1, 1));
        assert_eq!((care.fee, care.half_at), (100, 0));
        let care = CollectibleCare::new(true, (1, i32::MAX), i32::MAX, 1, (0, 0), currency);
        assert_eq!(care.prices.1, 1_000_000_000);
        assert_eq!(care.window(), i64::from(i32::MAX));
    }

    #[test]
    fn what_is_over_is_closed_when_it_is_looked_at() {
        let care = MarketCare::default();
        let mut stall = Stall::default();
        assert!(stall.list(&care, 0).is_none());
        assert!(stall.fill(vec![offer(1, 100), offer(2, 200)]));
        let list = stall.list(&care, 100 + WINDOW).unwrap_or_default();
        let states: Vec<State> = list.iter().map(|offer| offer.state).collect();
        assert_eq!(states, [State::Closed, State::Open]);
    }

    #[test]
    fn what_the_database_is_busy_with_is_not_asked_about_twice() {
        let mut stall = Stall::default();
        stall.fill(vec![offer(1, 0), offer(2, 0)]);
        assert_eq!(stall.hold(|offer| offer.id == 1).len(), 1);
        assert_eq!(stall.hold(|_| true).len(), 1);
        stall.sell(1, 9);
        stall.release(1, false);
        stall.release(2, true);
        let left = stall.hold(|_| true);
        assert_eq!(left.len(), 1);
        assert_eq!(left.first().map(|offer| offer.sold), Some(9));
    }

    #[test]
    fn nobody_is_paid_more_than_they_can_have() {
        let mut stall = Stall::default();
        let sold = |id, price| Offer {
            price,
            state: State::Sold,
            ..offer(id, 0)
        };
        stall.fill(vec![
            sold(1, i32::MAX - 100),
            sold(2, 60),
            sold(3, 30),
            sold(4, -5),
            offer(5, 0),
        ]);
        assert_eq!(stall.owed(0), (vec![1, 2, 3], i32::MAX - 10));
        assert_eq!(stall.owed(50), (vec![1, 3], i32::MAX - 70));
        assert_eq!(stall.owed(i32::MAX - 60), (vec![2], 60));
        assert_eq!(stall.owed(i32::MAX), (vec![], 0));
        stall.hold(|offer| offer.id == 1);
        assert_eq!(stall.owed(0), (vec![2, 3], 90));
    }

    #[test]
    fn a_minute_that_has_begun_counts() {
        assert_eq!(minutes_left(0, WINDOW), 0);
        assert_eq!(minutes_left(0, WINDOW - 1), 1);
        assert_eq!(minutes_left(0, WINDOW - 61), 2);
    }
}
