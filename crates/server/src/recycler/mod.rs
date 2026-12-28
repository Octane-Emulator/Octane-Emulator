//! What people get for furniture they are done with.
//!
//! The recycler takes so many things at once and gives a box for them, in which there is a prize already: furniture, or a
//! bubble to talk in. How good that is, is drawn: of each level but the first it is settled how rare it is, and the best is
//! tried first.

pub mod packet;
pub(crate) mod table;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use polaris_game::furniture::{MYSTERY_BOX, RECYCLER_BOX};

use crate::date::DateFormat;
use crate::furniture::{Article, Catalogue, StoredItem};
use crate::purse::{Booked, Booking};

/// The best level something is drawn from.
const BEST: i32 = 6;
/// The level something is from when it is from none of the others.
const COMMON: i32 = 1;
/// From which level on a prize is rare, and from which it is one of the best.
const RARE: i32 = 3;
const GRAND: i32 = 5;
/// The longest anybody waits: a day.
const LONGEST_PAUSE: i64 = 24 * 60 * 60;

/// How the recycler is run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RecyclerCare {
    /// Whether it takes anything.
    pub is_open: bool,
    /// Whether it gives the newer sort of box.
    pub gives_mystery_boxes: bool,
    /// How many duckets it costs.
    pub costs: i32,
    /// How many seconds somebody waits until they can use it again.
    pub pause: i64,
    /// How rare each level is: one in so many. What is not above 0 is never drawn.
    pub chances: BTreeMap<i32, i32>,
}

impl RecyclerCare {
    /// How it is run by what is set: whether it is open, the box it gives, what it costs, how long somebody waits and how
    /// rare each level is.
    #[must_use]
    pub fn new(
        is_open: bool,
        gives: &str,
        costs: i32,
        pause: i32,
        chances: BTreeMap<i32, i32>,
    ) -> Self {
        Self {
            is_open,
            gives_mystery_boxes: gives.trim().eq_ignore_ascii_case(MYSTERY_BOX),
            costs: costs.max(0),
            pause: i64::from(pause).clamp(0, LONGEST_PAUSE),
            chances,
        }
    }

    /// How rare a level is.
    #[must_use]
    pub fn chance(&self, level: i32) -> i32 {
        self.chances.get(&level).copied().unwrap_or(0)
    }

    /// The box it gives. A hotel without the newer one gives the older.
    #[must_use]
    pub fn gives<'a>(&self, catalogue: &'a Catalogue) -> Option<&'a Article> {
        let newer = catalogue.called(MYSTERY_BOX);
        let newer = newer.filter(|_| self.gives_mystery_boxes);
        newer.or_else(|| catalogue.called(RECYCLER_BOX))
    }

    /// The level a prize is drawn from. What is asked for numbers gives one below what it is asked.
    pub fn draw_level(&self, below: &mut impl FnMut(i32) -> i32) -> i32 {
        for level in (COMMON.saturating_add(1)..=BEST).rev() {
            let chance = self.chance(level);
            if chance > 0 && below(chance).saturating_add(1) == chance {
                return level;
            }
        }
        COMMON
    }
}

/// What is written on a box of this name that somebody gets today.
#[must_use]
pub fn day_on(name: &str, now: i64, timezone: &str) -> String {
    let pattern = if name == MYSTERY_BOX {
        "yyyy-MM-dd"
    } else {
        "d-M-yyyy"
    };
    DateFormat::new(pattern).write(now, timezone)
}

/// Something there is to win.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prize {
    /// Furniture, by its number in the catalogue.
    Furniture(i32),
    /// A bubble to talk in.
    Bubble(i32),
}

impl Prize {
    /// The prize that this number in a box stands for: furniture, or, below zero, a bubble. `None` is nothing.
    #[must_use]
    pub const fn in_box(number: i32) -> Option<Self> {
        match number {
            0 => None,
            1.. => Some(Self::Furniture(number)),
            _ => Some(Self::Bubble(number.saturating_neg())),
        }
    }

    /// The number a box has for it.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Furniture(article) => article,
            Self::Bubble(bubble) => bubble.saturating_neg(),
        }
    }
}

/// What there is to win on one level, in the order of its numbers.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Level {
    /// The furniture.
    pub furniture: BTreeSet<i32>,
    /// The bubbles.
    pub bubbles: BTreeSet<i32>,
}

/// Everything there is to win, by how good it is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Prizes(BTreeMap<i32, Level>);

impl Prizes {
    /// These, each with its level, but for furniture the hotel does not have.
    #[must_use]
    pub fn new(stored: impl IntoIterator<Item = (i32, Prize)>, catalogue: &Catalogue) -> Self {
        let mut levels: BTreeMap<i32, Level> = BTreeMap::new();
        for (level, prize) in stored {
            match prize {
                Prize::Bubble(bubble) => {
                    levels.entry(level).or_default().bubbles.insert(bubble);
                }
                Prize::Furniture(article) if catalogue.article(article).is_some() => {
                    levels.entry(level).or_default().furniture.insert(article);
                }
                Prize::Furniture(article) => {
                    tracing::warn!(level, article, "a prize of the recycler is no furniture");
                }
            }
        }
        Self(levels)
    }

    /// Each level with what is on it, the least first.
    pub fn levels(&self) -> impl ExactSizeIterator<Item = (i32, &Level)> {
        self.0.iter().map(|(&level, prizes)| (level, prizes))
    }

    /// Draws a prize from a level, each as likely as the others, but for the bubbles somebody has already.
    pub fn draw(
        &self,
        level: i32,
        owned: &HashSet<i32>,
        below: &mut impl FnMut(i32) -> i32,
    ) -> Option<Prize> {
        let level = self.0.get(&level)?;
        let furniture = level.furniture.iter().copied().map(Prize::Furniture);
        let bubbles = level.bubbles.iter().copied();
        let bubbles = bubbles.filter(|bubble| !owned.contains(bubble));
        let prizes: Vec<Prize> = furniture.chain(bubbles.map(Prize::Bubble)).collect();
        let count = i32::try_from(prizes.len())
            .ok()
            .filter(|&count| count > 0)?;
        let drawn = usize::try_from(below(count)).ok()?;
        prizes.get(drawn).copied()
    }

    /// The best level something is on, or 0 when it is on none.
    #[must_use]
    pub fn level_of(&self, prize: Prize) -> i32 {
        let has_it = |level: &Level| match prize {
            Prize::Furniture(article) => level.furniture.contains(&article),
            Prize::Bubble(bubble) => level.bubbles.contains(&bubble),
        };
        let levels = self.levels().filter(|(_, level)| has_it(level));
        levels.map(|(level, _)| level).max().unwrap_or(0).max(0)
    }
}

/// What it counts for that something of this level came out of a box.
#[must_use]
pub fn counts_for(level: i32) -> Vec<&'static str> {
    let mut names = vec!["RecycleBoxOpener", "RecycleEcoprizes"];
    names.extend((level >= RARE).then_some("RecyclerRarePrize"));
    names.extend((level >= GRAND).then_some("RecyclerGrandPrize"));
    names
}

/// What somebody gives, and gets for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exchange {
    /// Who.
    pub user: i32,
    /// What they give.
    pub spent: Vec<i32>,
    /// The box they get, by its number in the catalogue.
    pub gives: i32,
    /// The day that is written on it.
    pub day: String,
    /// What is in it.
    pub prize: Prize,
    /// What they pay, if anything.
    pub booking: Option<Booking>,
}

/// It is done: the box, and what is left of the money.
#[derive(Debug, Clone, PartialEq)]
pub struct Exchanged {
    /// The box.
    pub gives: Vec<StoredItem>,
    /// What they have now of what they have paid with, if they have paid.
    pub paid: Option<Booked>,
}

/// What came of opening a box.
#[derive(Debug, Clone, PartialEq)]
pub enum Opened {
    /// This furniture was in it.
    Furniture(Vec<StoredItem>),
    /// This bubble was in it, which is new to them if this is so.
    Bubble(i32, bool),
    /// Nothing was in it, and it is gone.
    Empty,
    /// It is as it was: it is not theirs, or what is in it is no furniture.
    Shut,
}
