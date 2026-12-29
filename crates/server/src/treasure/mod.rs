//! Treasure hunts: furniture that is hidden in rooms, and what there is for whoever has found it all.
//!
//! Nothing is asked for it. Somebody who clicks a piece has found it.

pub mod packet;
pub mod records;
mod table;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::prize::Present;
use crate::purse::{Booking, Currency};
use crate::shop::Good;

/// Who gives what there is for it.
pub const GIVER: &str = "Treasure Hunt";

/// A hunt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hunt {
    /// Its number.
    pub id: i32,
    /// What the client has its texts by.
    pub code: String,
    /// How many points somebody must have for their achievements.
    pub level: i32,
    /// The same for those in the club.
    pub level_in_club: i32,
    /// The badge there is for it, if there is one.
    pub badge: String,
    /// The furniture there is for it, or zero.
    pub furniture: i32,
    /// How much money there is for it, and which.
    pub pay: (Currency, i32),
}

impl Hunt {
    /// Whether somebody with so many points can find anything of it.
    #[must_use]
    pub const fn lets(&self, points: i32, is_in_club: bool) -> bool {
        points
            >= if is_in_club {
                self.level_in_club
            } else {
                self.level
            }
    }

    /// What somebody gets who has been through it. Furniture is left out that the hotel does not know.
    #[must_use]
    pub fn present(&self, user: i32, is_known: impl FnOnce(i32) -> bool) -> Present {
        let badge = (!self.badge.trim().is_empty()).then(|| Good::Badge(self.badge.clone()));
        let is_known = self.furniture > 0 && is_known(self.furniture);
        let furniture = is_known.then(|| Good::piece(self.furniture, String::new()));
        let (currency, amount) = self.pay;
        let pay = || Booking::grant(user, currency, amount, "economy.api.currency");
        Present {
            user,
            pay: (amount > 0).then(pay),
            goods: badge.into_iter().chain(furniture).collect(),
            owed: None,
        }
    }
}

/// What the database knows of hunts.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Hunts {
    /// All that are on.
    pub hunts: Vec<Hunt>,
    /// The pieces that are hidden: the hunt, and which.
    pub hidden: Vec<(i32, i32)>,
    /// The hunts somebody has been through already.
    pub won: Vec<i32>,
}

/// The hunts of a hotel, to be found by what is hidden.
#[derive(Debug, Default)]
pub struct Map {
    hunts: HashMap<i32, (Arc<Hunt>, i32)>,
    hidden: HashMap<i32, i32>,
    won: HashSet<i32>,
}

impl From<Hunts> for Map {
    fn from(hunts: Hunts) -> Self {
        let mut pieces: HashMap<i32, i32> = HashMap::new();
        for (hunt, _) in &hunts.hidden {
            let count = pieces.entry(*hunt).or_default();
            *count = count.saturating_add(1);
        }
        let known = hunts.hunts.into_iter().filter_map(|hunt| {
            let count = pieces.get(&hunt.id).copied()?;
            Some((hunt.id, (Arc::new(hunt), count)))
        });
        Self {
            hunts: known.collect(),
            hidden: hunts
                .hidden
                .into_iter()
                .map(|(hunt, item)| (item, hunt))
                .collect(),
            won: hunts.won.into_iter().collect(),
        }
    }
}

impl Map {
    /// The hunt this piece belongs to, and how many it has.
    #[must_use]
    pub fn hunt_of(&self, item: i32) -> Option<(Arc<Hunt>, i32)> {
        self.hunts.get(self.hidden.get(&item)?).cloned()
    }

    /// Somebody has been through a hunt. Whether they are the first.
    pub fn win(&mut self, hunt: i32) -> bool {
        self.won.insert(hunt)
    }
}

/// How somebody stands who has clicked a piece that is hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Trail {
    /// How many they have found.
    pub found: i32,
    /// Whether it is over for them.
    pub is_over: bool,
}
