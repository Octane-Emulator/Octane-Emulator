//! Collectibles: things of which there are only so many, each with a number of its own, that somebody has beside what
//! they are for in the hotel.
//!
//! There are [products](Product), and whoever has one has a [token](Token) of it, with its place in the series. What
//! somebody has counts for a [score](Collector::score) and with that a level. Whoever has everything of a
//! [set](Collection) is given something for it once, and so is whoever comes to a level. Tokens can be passed on, but
//! not to be given the same for them again: that is what [`spent`](Collector::spent) is for.

pub mod packet;
pub(crate) mod table;

use std::collections::{BTreeMap, HashMap, HashSet};

use polaris_game::room::profile::Gender;

use crate::purse::{Booked, Booking, Currency};
use crate::shop::Receipt;

/// The longest code of a product or name of a set.
pub(crate) const LONGEST_CODE: usize = 64;
/// How much of what somebody wears is told.
const MOST_WORN: usize = 16;
/// What an outfit is of when nothing says so.
const AVATAR: &str = "habbo:avatar";

/// The kinds of products that mean something to the hotel. Bubbles and pets are there as well, and are only for having.
pub mod kind {
    /// Something for a wall.
    pub const WALL: i32 = 0;
    /// Something for the floor.
    pub const FLOOR: i32 = 1;
    /// An effect.
    pub const EFFECT: i32 = 2;
    /// A badge.
    pub const BADGE: i32 = 4;
    /// Clothing, which comes as furniture.
    pub const CLOTHING: i32 = 11;
}

/// What is settled about collectibles.
#[derive(Debug, Clone, PartialEq, Eq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a setting of its own"
)]
pub struct CollectorCare {
    /// Whether there are any. Otherwise hardly anything about them is answered.
    pub is_on: bool,
    /// What they are bought with.
    pub emeralds: Currency,
    /// What stamps are bought with, and passing collectibles on is paid with.
    pub silver: Currency,
    /// Whether somebody gets what a collectible stands for as well: the furniture, the badge or the effect.
    pub delivers: bool,
    /// How much it takes to get to the next level.
    pub step: i32,
    /// How much silver it costs to pass one on.
    pub fee: i32,
    /// Whether furniture can be made into collectibles.
    pub mints: bool,
    /// Whether furniture that stands for emeralds can be changed for those.
    pub redeems_emeralds: bool,
    /// Whether looks can be put on that somebody has as a collectible.
    pub has_outfits: bool,
}

impl Default for CollectorCare {
    fn default() -> Self {
        Self {
            is_on: false,
            emeralds: Currency::new(1001),
            silver: Currency::new(1000),
            delivers: true,
            step: 1000,
            fee: 10,
            mints: true,
            redeems_emeralds: true,
            has_outfits: true,
        }
    }
}

impl CollectorCare {
    /// Whether looks can be put on.
    #[must_use]
    pub const fn dresses(&self) -> bool {
        self.is_on && self.has_outfits
    }

    /// What it costs to pass so many on.
    #[must_use]
    pub fn fee_for(&self, tokens: usize) -> i32 {
        i32::try_from(tokens)
            .unwrap_or(i32::MAX)
            .saturating_mul(self.fee)
    }
}

/// Whether something can be the code of a product, or of a set.
#[must_use]
pub fn is_code(code: &str) -> bool {
    (1..=LONGEST_CODE).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-.:".contains(&byte))
}

/// What the client calls where somebody keeps their collectibles.
#[must_use]
pub fn wallet_of(user: i32) -> String {
    format!("hotel-{user}")
}

/// Whether a client means somebody's own, by what it calls it.
#[must_use]
pub fn is_wallet_of(user: i32, wallet: &str) -> bool {
    wallet.is_empty() || wallet == wallet_of(user)
}

/// Something that can be collected.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Product {
    /// What it goes by.
    pub code: String,
    /// What kind of thing it is. See [`kind`].
    pub kind: i32,
    /// Which thing of that kind: the number of the furniture or of the effect, or the code of the badge.
    pub thing: String,
    /// What having it counts for.
    pub score: i32,
    /// How rare it is said to be.
    pub rarity: String,
    /// What the pet looks like, if it is one.
    pub pet: String,
    /// The parts of a figure it is, if it is clothing. What it does not say itself its furniture does.
    pub parts: Vec<i32>,
    /// The set it belongs to.
    pub collection: Option<String>,
    /// What it costs in emeralds.
    pub price: i32,
    /// Whether it is for sale, if it costs anything.
    pub is_sold: bool,
    /// How many there can be, or below zero as many as anybody wants.
    pub limit: i32,
    /// How many there are.
    pub minted: i32,
}

impl Product {
    /// Whether there can be another.
    #[must_use]
    pub const fn has_more(&self) -> bool {
        self.limit < 0 || self.minted < self.limit
    }

    /// Whether it is in the shop.
    #[must_use]
    pub const fn is_for_sale(&self) -> bool {
        self.is_sold && self.price > 0
    }

    /// Whether it stands for furniture.
    #[must_use]
    pub const fn is_furniture(&self) -> bool {
        matches!(self.kind, kind::WALL | kind::FLOOR | kind::CLOTHING)
    }
}

/// The numbers in a list, with a `,` or a `;` between each and the next. What is none is passed over.
#[must_use]
pub fn numbers(list: &str) -> Vec<i32> {
    list.split([',', ';'])
        .filter_map(|number| number.trim().parse().ok())
        .collect()
}

/// The parts of a figure that a piece of furniture says it is, by its details.
#[must_use]
pub fn parts_in(details: &str) -> Vec<i32> {
    let details = details.replace(' ', "");
    let is_number = |part: &str| {
        (1..=9).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    if details == "0" || !details.split(',').all(is_number) {
        return Vec::new();
    }
    numbers(&details)
}

/// Products that belong together.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Collection {
    /// What it goes by.
    pub id: String,
    /// What it is called.
    pub name: String,
    /// What having all of it counts for.
    pub score: i32,
    /// The product somebody gets who has all of it.
    pub reward: Option<String>,
    /// The product somebody gets who has all of it by the end of this time.
    pub bonus: Option<String>,
    /// From when to when that is, in seconds since 1970. It never is when there is no end.
    pub bonus_time: (i64, i64),
}

/// One of a product, which somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    /// Its number, which no other has.
    pub id: i64,
    /// The code of the product.
    pub product: String,
    /// Which of the series it is, from one on.
    pub serial: i32,
}

/// Something for whoever comes to a level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelReward {
    /// Its number.
    pub id: i32,
    /// The level.
    pub level: i32,
    /// The code of the product.
    pub product: String,
    /// How often somebody can have it.
    pub times: i32,
    /// From when to when it can be had, in seconds since 1970, or 0 for always.
    pub time: (i64, i64),
}

impl LevelReward {
    /// What it is written down as that somebody has had it.
    #[must_use]
    pub fn key(&self) -> String {
        format!("level:{}", self.id)
    }

    /// Whether somebody on this level can have it now.
    #[must_use]
    pub const fn is_open(&self, level: i32, now: i64) -> bool {
        let (from, to) = self.time;
        level >= self.level && (from <= 0 || now >= from) && (to <= 0 || now <= to)
    }
}

/// Something somebody can be given for what they have, or cannot any more or yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// What it is written down as.
    pub key: String,
    /// How often they have had it.
    pub had: i32,
    /// Whether they can have it now.
    pub is_open: bool,
}

/// How far somebody is with a set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Progress<'a> {
    /// The set.
    pub collection: &'a Collection,
    /// What is in it, and how many of each they have.
    pub products: Vec<(&'a Product, i32)>,
    /// What what they have of it counts for, and what all of it would.
    pub score: (i32, i32),
    /// Whether they have all of it.
    pub is_complete: bool,
    /// What there is for that for a time, if anything.
    pub bonus: Option<(&'a Product, Claim)>,
    /// What there is for that, if anything.
    pub reward: Option<(&'a Product, Claim)>,
}

/// Something that somebody is to have for what they have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Due {
    /// What it is written down as.
    pub key: String,
    /// The code of the product.
    pub product: String,
    /// How often they can have it in all, and how often they still can.
    pub times: (i32, i32),
    /// The tokens it is for, for which nobody else is given the same.
    pub tokens: Vec<i64>,
}

/// What somebody has come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// What everything they have counts for.
    pub score: i32,
    /// The most it ever has.
    pub highest: i32,
    /// Their level.
    pub level: i32,
}

/// The level of whoever has this score, when each takes this much.
#[must_use]
pub fn level(score: i32, step: i32) -> i32 {
    let levels = (step > 0).then(|| score.max(0).checked_div(step));
    levels.flatten().unwrap_or(0).saturating_add(1)
}

/// Everything there is to know to see what somebody has collected.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Collector {
    /// Every product, in order.
    pub products: Vec<Product>,
    /// The sets there are, in order.
    pub collections: Vec<Collection>,
    /// What there is for each level, in order.
    pub rewards: Vec<LevelReward>,
    /// What they have, the oldest first.
    pub tokens: Vec<Token>,
    /// How often they have had what is written down as this.
    pub had: HashMap<String, i32>,
    /// For which of their tokens somebody else has been given what is written down as this.
    pub spent: HashSet<(String, i64)>,
    /// How many stamps they have.
    pub stamps: i32,
    /// The highest score they are known to have had.
    pub highest: i32,
}

impl Collector {
    /// The product of this code.
    #[must_use]
    pub fn product(&self, code: &str) -> Option<&Product> {
        self.products.iter().find(|product| product.code == code)
    }

    /// How many they have of each product, but for those tokens somebody has had this for.
    fn counts(&self, without: Option<&str>) -> HashMap<&str, i32> {
        let mut counts: HashMap<&str, i32> = HashMap::new();
        for token in &self.tokens {
            if without.is_none_or(|key| self.is_unspent(key, token)) {
                let count = counts.entry(&token.product).or_default();
                *count = count.saturating_add(1);
            }
        }
        counts
    }

    fn is_unspent(&self, key: &str, token: &Token) -> bool {
        self.spent.is_empty() || !self.spent.contains(&(key.to_owned(), token.id))
    }

    fn products_of(&self, collection: &Collection) -> impl Iterator<Item = &Product> + Clone {
        let id = Some(collection.id.clone());
        self.products
            .iter()
            .filter(move |product| product.collection == id)
    }

    /// Whether these are all that is in a set, which has to be something.
    fn is_complete(&self, collection: &Collection, counts: &HashMap<&str, i32>) -> bool {
        let mut products = self.products_of(collection).peekable();
        products.peek().is_some()
            && products.all(|product| counts.contains_key(product.code.as_str()))
    }

    fn score_of(&self, counts: &HashMap<&str, i32>) -> i32 {
        let products = self.products.iter();
        let products = products.filter(|product| counts.contains_key(product.code.as_str()));
        let collections = self.collections.iter();
        let collections = collections.filter(|collection| self.is_complete(collection, counts));
        products
            .map(|product| product.score)
            .chain(collections.map(|collection| collection.score))
            .fold(0, |sum, score| sum.saturating_add(score.max(0)))
    }

    /// What everything they have counts for: each product once, and every set they have all of.
    #[must_use]
    pub fn score(&self) -> i32 {
        self.score_of(&self.counts(None))
    }

    /// What they have come to, when each level takes this much.
    #[must_use]
    pub fn standing(&self, step: i32) -> Standing {
        let score = self.score();
        Standing {
            score,
            highest: self.highest.max(score),
            level: level(score, step),
        }
    }

    /// One token of each product of a set that nobody else has had this for. `None` when there is not one of each.
    fn earns(&self, key: &str, collection: &Collection) -> Option<Vec<i64>> {
        let tokens: Option<Vec<i64>> = self
            .products_of(collection)
            .map(|product| {
                let mut tokens = self.tokens.iter();
                let token = tokens
                    .find(|token| token.product == product.code && self.is_unspent(key, token));
                token.map(|token| token.id)
            })
            .collect();
        tokens.filter(|tokens| !tokens.is_empty())
    }

    /// How far they are with each set.
    #[must_use]
    pub fn progress(&self, now: i64) -> Vec<Progress<'_>> {
        let counts = self.counts(None);
        let claim = |key: String, collection: &Collection, is_open: bool| {
            let had = self.had.get(&key).copied().unwrap_or(0);
            // The tokens may have come from somebody who has had it for them already.
            let is_open = is_open && had < 1 && self.earns(&key, collection).is_some();
            Claim { key, had, is_open }
        };
        let of = |collection| {
            let products: Vec<_> = self
                .products_of(collection)
                .map(|product| {
                    let count = counts.get(product.code.as_str());
                    (product, count.copied().unwrap_or(0))
                })
                .collect();
            let sum = |which: fn(i32) -> bool| {
                let products = products.iter().filter(|(_, count)| which(*count));
                products.fold(0_i32, |sum, (product, _)| {
                    sum.saturating_add(product.score.max(0))
                })
            };
            let score = (sum(|count| count > 0), sum(|_| true));
            let is_complete = self.is_complete(collection, &counts);
            let (from, to) = collection.bonus_time;
            let is_on = to > 0 && now >= from && now <= to;
            let product = |code: &Option<String>| self.product(code.as_deref()?);
            Progress {
                collection,
                score,
                is_complete,
                bonus: product(&collection.bonus).map(|product| {
                    let key = format!("bonus:{}", collection.id);
                    (product, claim(key, collection, is_complete && is_on))
                }),
                reward: product(&collection.reward).map(|product| {
                    let key = format!("reward:{}", collection.id);
                    (product, claim(key, collection, is_complete))
                }),
                products,
            }
        };
        self.collections.iter().map(of).collect()
    }

    /// What they are given for having all of a set, if they can have it now: what there is for a time, or the other.
    #[must_use]
    pub fn due_for_set(&self, collection: &str, is_bonus: bool, now: i64) -> Option<Due> {
        let mut sets = self.progress(now).into_iter();
        let set = sets.find(|set| set.collection.id == collection)?;
        let (product, claim) = if is_bonus { set.bonus } else { set.reward }?;
        let tokens = self.earns(&claim.key, set.collection)?;
        claim.is_open.then(|| Due {
            key: claim.key,
            product: product.code.clone(),
            times: (1, 1),
            tokens,
        })
    }

    /// What they can have for their level, when each takes this much, and how often they have had it.
    ///
    /// Tokens somebody else has had it for do not count for it.
    #[must_use]
    pub fn open_rewards(&self, step: i32, now: i64) -> Vec<(&LevelReward, &Product, i32)> {
        let is_open = |reward: &&LevelReward| {
            let score = self.score_of(&self.counts(Some(&reward.key())));
            reward.is_open(level(score, step), now)
        };
        self.rewards
            .iter()
            .filter(is_open)
            .filter_map(|reward| {
                let had = self.had.get(&reward.key()).copied().unwrap_or(0);
                let product = self.product(&reward.product)?;
                (had < reward.times).then_some((reward, product, had))
            })
            .collect()
    }

    /// The same, as what they are to be given.
    #[must_use]
    pub fn due_for_levels(&self, step: i32, now: i64) -> Vec<Due> {
        let tokens: Vec<i64> = self.tokens.iter().map(|token| token.id).collect();
        let due = |(reward, product, had): (&LevelReward, &Product, i32)| Due {
            key: reward.key(),
            product: product.code.clone(),
            times: (reward.times, reward.times.saturating_sub(had)),
            // Without levels anybody can have it, for nothing they have.
            tokens: if step > 0 { tokens.clone() } else { Vec::new() },
        };
        self.open_rewards(step, now).into_iter().map(due).collect()
    }

    /// The parts of a figure they may wear for the clothing they have, each once.
    #[must_use]
    pub fn parts(&self) -> Vec<i32> {
        let mut parts = Vec::new();
        for token in &self.tokens {
            let product = self.product(&token.product);
            let product = product.filter(|product| product.kind == kind::CLOTHING);
            for &part in product.iter().flat_map(|product| &product.parts) {
                if !parts.contains(&part) {
                    parts.push(part);
                }
            }
        }
        parts
    }

    /// Whether any of these is clothing.
    #[must_use]
    pub fn has_clothing(&self, tokens: &[Token]) -> bool {
        tokens.iter().any(|token| {
            let product = self.product(&token.product);
            product.is_some_and(|product| product.kind == kind::CLOTHING)
        })
    }

    /// Which of what they have somebody who looks like this wears: the look they have put on, if it is of this token,
    /// and then the clothing in the order of its codes.
    #[must_use]
    pub fn worn(&self, look: &str, outfit: Option<i64>) -> Vec<Worn<'_>> {
        let mut lowest: BTreeMap<&str, i32> = BTreeMap::new();
        for token in &self.tokens {
            let serial = lowest.entry(&token.product).or_insert(token.serial);
            *serial = token.serial.min(*serial);
        }
        let outfit = self
            .tokens
            .iter()
            .find(|token| Some(token.id) == outfit)
            .and_then(|token| Some((self.product(&token.product)?, token.serial)));
        let parts = parts_of(look);
        let clothing = lowest.into_iter().filter_map(|(code, serial)| {
            let product = self.product(code)?;
            let is_other = outfit.is_none_or(|(outfit, _)| outfit.code != product.code);
            let is_worn = product.kind == kind::CLOTHING
                && product.parts.iter().any(|part| parts.contains(part));
            (is_other && is_worn).then_some((product, serial, false))
        });
        outfit
            .map(|(product, serial)| (product, serial, true))
            .into_iter()
            .chain(clothing)
            .take(MOST_WORN)
            .map(|(product, serial, is_outfit)| Worn {
                product,
                serial,
                is_outfit,
            })
            .collect()
    }
}

/// The parts a figure is made of.
fn parts_of(look: &str) -> HashSet<i32> {
    look.split('.')
        .filter_map(|part| part.split('-').nth(1)?.parse().ok())
        .collect()
}

/// A collectible that somebody wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worn<'a> {
    /// What.
    pub product: &'a Product,
    /// Which of the series.
    pub serial: i32,
    /// Whether it is a whole look.
    pub is_outfit: bool,
}

/// A product that may be in a box, and how likely that is.
pub type Lot = (String, i32);

/// Draws one of these, by numbers that are each below what is asked. `None` when none of them can come.
pub fn draw<'a>(lots: &'a [Lot], below: &mut impl FnMut(i32) -> i32) -> Option<&'a Lot> {
    let weight = |lot: &Lot| i64::from(lot.1.max(0));
    let all: i64 = lots.iter().map(weight).sum();
    if all <= 0 {
        return None;
    }
    let mut left = i64::from(below(i32::try_from(all).unwrap_or(i32::MAX)));
    lots.iter().find(|lot| {
        let is_it = left < weight(lot);
        left = left.saturating_sub(weight(lot));
        is_it
    })
}

/// Furniture that can be made into a collectible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relic {
    /// The number of the furniture.
    pub article: i32,
    /// The code of the product.
    pub product: String,
    /// How many stamps it takes.
    pub price: i32,
    /// From when to when that can be done, in seconds since 1970. It cannot when there is no end.
    pub time: (i64, i64),
}

impl Relic {
    /// Whether it can be done now.
    #[must_use]
    pub const fn is_open(&self, now: i64) -> bool {
        let (from, to) = self.time;
        (from <= 0 || now >= from) && to > 0 && now <= to
    }
}

/// Stamps that can be bought.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StampOffer {
    /// Its number.
    pub id: i32,
    /// What it shows.
    pub product: String,
    /// What it costs in silver.
    pub price: i32,
    /// How many stamps it is.
    pub amount: i32,
}

/// A look that somebody has as a collectible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outfit {
    /// The number of the token.
    pub token: i64,
    /// What it looks like.
    pub figure: String,
    /// For whom it is.
    pub gender: Gender,
    /// What sort of look it is, for the client.
    pub sort: String,
}

/// The look somebody has put on that way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WornOutfit {
    /// The number of the token.
    pub token: i64,
    /// What it looks like.
    pub figure: String,
    /// What they looked like before.
    pub before: (String, Gender),
}

impl WornOutfit {
    /// Whether somebody who looks like this still wears it.
    #[must_use]
    pub fn is_worn(&self, look: &str) -> bool {
        let figure = self.figure.trim();
        !figure.is_empty() && figure.to_lowercase() == look.trim().to_lowercase()
    }
}

/// For whom a look is, by how that is written.
#[must_use]
pub fn gender(written: &str) -> Gender {
    if written.trim_start().starts_with(['F', 'f']) {
        Gender::Female
    } else {
        Gender::Male
    }
}

/// The number of a token as a client writes it.
#[must_use]
pub fn token_id(written: &str) -> Option<i64> {
    let written = written.trim();
    let is_number = written.len() <= 19 && written.bytes().all(|byte| byte.is_ascii_digit());
    let id = is_number.then(|| written.parse().ok()).flatten();
    id.filter(|&id| id > 0)
}

/// A way to come by collectibles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Way {
    /// Somebody buys one of this product, for this.
    Bought(String, Booking),
    /// Somebody has all of this set, and wants what there is for that, or, if this is so, what there is for a time.
    Set(String, bool),
    /// Somebody wants everything there is for their level, when each takes this much.
    Levels(i32),
    /// Somebody has this made into one, which is this piece of furniture.
    Relic(i32, i32),
    /// Somebody opens this, which is this piece of furniture.
    Box(i32, i32),
    /// Somebody is given one of this product by the staff.
    Given(String),
    /// Somebody is given one of this product by the hotel's website.
    Sent(String),
}

/// What somebody has come by.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Gains {
    /// The tokens.
    pub tokens: Vec<Token>,
    /// What they stand for, and what was paid.
    pub receipt: Receipt,
}

/// Somebody has passed everything on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handover {
    /// The tokens.
    pub tokens: Vec<Token>,
    /// What the books say of what it cost, if it cost anything.
    pub paid: Option<Booked>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn product(code: &str, score: i32, set: &str) -> Product {
        Product {
            code: code.to_owned(),
            score,
            collection: (!set.is_empty()).then(|| set.to_owned()),
            limit: -1,
            ..Product::default()
        }
    }

    fn token(id: i64, product: &str, serial: i32) -> Token {
        Token {
            id,
            product: product.to_owned(),
            serial,
        }
    }

    /// Two of a set of two, one of them twice, and one of another of two.
    fn collector() -> Collector {
        let set = |id: &str, score| Collection {
            id: id.to_owned(),
            score,
            reward: Some("prize".to_owned()),
            bonus: Some("extra".to_owned()),
            bonus_time: (100, 200),
            ..Collection::default()
        };
        Collector {
            products: vec![
                product("a", 10, "one"),
                product("b", 20, "one"),
                product("c", 5, "two"),
                product("d", -7, "two"),
                product("prize", 1, ""),
                product("extra", 1, ""),
            ],
            collections: vec![set("one", 100), set("two", 100), set("none", 100)],
            rewards: vec![LevelReward {
                id: 4,
                level: 2,
                product: "prize".to_owned(),
                times: 3,
                time: (0, 0),
            }],
            tokens: vec![
                token(1, "a", 9),
                token(2, "a", 3),
                token(3, "b", 1),
                token(4, "c", 1),
                token(5, "gone", 1),
            ],
            ..Collector::default()
        }
    }

    #[test]
    fn each_product_counts_once_and_so_does_a_whole_set() {
        let mut collector = collector();
        assert_eq!(collector.score(), 135);
        collector.highest = 500;
        let standing = collector.standing(50);
        assert_eq!((standing.highest, standing.level), (500, 3));
        assert_eq!((level(-5, 10), level(5, 0), level(20, 10)), (1, 1, 3));
    }

    #[test]
    fn a_whole_set_is_worth_something_once_and_for_a_time_more() {
        let mut collector = collector();
        let given = |due: Option<Due>| due.map(|due| (due.key, due.product, due.tokens));
        let right = |tokens| Some(("reward:one".to_owned(), "prize".to_owned(), tokens));
        let due = collector.due_for_set("one", false, 99);
        assert_eq!(given(due), right(vec![1, 3]));
        for (now, is) in [(99, false), (100, true), (200, true), (201, false)] {
            assert_eq!(
                collector.due_for_set("one", true, now).is_some(),
                is,
                "{now}"
            );
        }
        for set in ["two", "none", "nowhere"] {
            assert_eq!(collector.due_for_set(set, false, 150), None);
        }
        // Somebody else has had it for the first, but not for the second.
        collector.spent.insert(("reward:one".to_owned(), 1));
        let due = collector.due_for_set("one", false, 99);
        assert_eq!(given(due), right(vec![2, 3]));
        collector.spent.insert(("reward:one".to_owned(), 2));
        assert_eq!(collector.due_for_set("one", false, 99), None);
        assert!(collector.due_for_set("one", true, 150).is_some());
        collector.had.insert("bonus:one".to_owned(), 1);
        assert_eq!(collector.due_for_set("one", true, 150), None);
        let sets = collector.progress(150);
        assert_eq!(sets.first().map(|set| set.score), Some((30, 30)));
        assert_eq!(sets.get(1).map(|set| set.score), Some((5, 5)));
    }

    #[test]
    fn a_level_counts_what_nobody_else_has_had_it_for() {
        let mut collector = collector();
        collector.had.insert("level:4".to_owned(), 1);
        let due = collector.due_for_levels(100, 5);
        let due: Vec<_> = due
            .iter()
            .map(|due| (due.times, due.tokens.len()))
            .collect();
        assert_eq!(due, [((3, 2), 5)]);
        collector.spent.insert(("level:4".to_owned(), 3));
        assert_eq!(collector.due_for_levels(100, 5), []);
        assert_eq!(collector.due_for_levels(7, 5).len(), 1);
    }

    #[test]
    fn a_reward_has_its_time() {
        let reward = |time| LevelReward {
            id: 1,
            level: 2,
            product: String::new(),
            times: 1,
            time,
        };
        assert!(!reward((0, 0)).is_open(1, 5));
        assert!(reward((0, 0)).is_open(2, 5));
        assert!(!reward((6, 0)).is_open(2, 5));
        assert!(!reward((0, 4)).is_open(2, 5));
        assert!(reward((5, 5)).is_open(2, 5));
        let relic = |time| Relic {
            article: 1,
            product: String::new(),
            price: 1,
            time,
        };
        assert!(!relic((0, 0)).is_open(5), "it needs an end");
        assert!(relic((0, 5)).is_open(5));
        assert!(!relic((6, 9)).is_open(5));
    }

    #[test]
    fn the_likelier_comes_more_often() {
        let lots = [
            ("a".to_owned(), 2),
            ("b".to_owned(), 0),
            ("c".to_owned(), -4),
            ("d".to_owned(), 1),
        ];
        let drawn = |roll| {
            draw(&lots, &mut |all| {
                assert_eq!(all, 3);
                roll
            })
            .map(|lot| lot.0.as_str())
        };
        assert_eq!(
            [drawn(0), drawn(1), drawn(2)],
            [Some("a"), Some("a"), Some("d")]
        );
        let [_, none, less, _] = &lots;
        assert_eq!(draw(&[none.clone(), less.clone()], &mut |_| 0), None);
    }

    #[test]
    fn what_somebody_wears_is_told_with_its_lowest_number() {
        let mut collector = collector();
        for product in &mut collector.products {
            product.kind = kind::CLOTHING;
            product.parts = vec![product.score, 210];
        }
        let worn = |look, outfit| {
            let worn = collector.worn(look, outfit);
            let told = worn
                .iter()
                .map(|worn| format!("{}{}", worn.product.code, worn.serial));
            told.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(worn("hd-180-1.ch-10-66", None), "a3");
        assert_eq!(worn("ch-210-66.x.lg-", None), "a3 b1 c1");
        assert_eq!(worn("ch-210-66", Some(1)), "a9 b1 c1");
        assert_eq!(worn("ch-1-2", Some(5)), "");
        assert_eq!(collector.parts(), [10, 210, 20, 5]);
    }

    #[test]
    fn what_clients_and_tables_write_is_read_with_care() {
        assert!(is_code("nft_h4la-duck.2:x"));
        for bad in ["", "a b", "é", &"a".repeat(65)] {
            assert!(!is_code(bad), "{bad}");
        }
        assert_eq!(numbers(" 3 ;x,4,,-5"), [3, 4, -5]);
        assert_eq!(parts_in("3, 4"), [3, 4]);
        for none in ["", "0", "3,", "a", "1234567890"] {
            assert!(parts_in(none).is_empty(), "{none}");
        }
        assert_eq!(token_id(" 12 "), Some(12));
        for none in ["", "0", "-1", "+1", "1a", "99999999999999999999"] {
            assert_eq!(token_id(none), None, "{none}");
        }
        assert_eq!(
            (gender(" f"), gender("M"), gender("")),
            (Gender::Female, Gender::Male, Gender::Male)
        );
        assert!(is_wallet_of(7, "") && is_wallet_of(7, "hotel-7") && !is_wallet_of(7, "hotel-8"));
    }

    #[test]
    fn a_look_is_worn_for_as_long_as_it_is_that() {
        let outfit = |figure: &str| WornOutfit {
            token: 1,
            figure: figure.to_owned(),
            before: (String::new(), Gender::Male),
        };
        assert!(outfit(" hd-1-2.CH-3").is_worn("HD-1-2.ch-3 "));
        assert!(!outfit("hd-1-2").is_worn("hd-1-3"));
        assert!(!outfit("").is_worn(""));
    }
}
