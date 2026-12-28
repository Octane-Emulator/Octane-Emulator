//! What people get further with by what they do, level after level.
//!
//! Each [`Achievement`] counts one thing, and has levels that take more and more of it. Whoever gets to one is paid
//! for it, has points for it, and wears its badge in place of the one of the level before.
//!
//! How far somebody is stands in the database, and only what is written there counts. The hotel keeps a copy for whoever
//! is in it, to list and to leave out what comes to nothing. What is done for somebody who is away waits in a table of its
//! own until they come.

pub mod packet;
pub(crate) mod table;

use std::collections::BTreeMap;
use std::sync::Arc;

pub use polaris_game::Step;

use crate::purse::{Booked, Currency};

/// What the code of a badge for an achievement begins with.
pub const PREFIX: &str = "ACH_";

/// A level of an achievement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Level {
    /// Which, from 1 up.
    pub level: i32,
    /// How much somebody is paid for getting to it.
    pub reward: i32,
    /// Of what.
    pub currency: Currency,
    /// How many points they have for it.
    pub points: i32,
    /// How far they have to be.
    pub needed: i32,
}

/// Something that is counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Achievement {
    /// Its number, which is that of its first level.
    pub id: i32,
    /// Its name.
    pub name: String,
    /// What it is listed under, in small letters.
    pub category: String,
    /// What it is listed under there.
    pub subcategory: String,
    /// Whether people can get further with it, and see it: the client's own number for that.
    pub state: i16,
    /// How the client shows how far somebody is.
    pub display: i32,
    /// Its levels.
    pub levels: BTreeMap<i32, Level>,
}

impl Achievement {
    /// Whether anybody gets further with it. It is switched off otherwise, or was there for a time only.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        !matches!(self.state, 0 | 2 | 3)
    }

    /// The highest level of somebody who is this far.
    #[must_use]
    pub fn level_at(&self, progress: i32) -> Option<&Level> {
        let mut levels = self.levels.values().rev();
        levels.find(|level| progress > 0 && progress >= level.needed)
    }

    /// The level after this one, or the first after 0.
    #[must_use]
    pub fn level_after(&self, level: i32) -> Option<&Level> {
        self.levels.get(&level.checked_add(1)?)
    }

    /// Whether there is nothing left to get to for somebody who is this far.
    #[must_use]
    pub fn is_done(&self, progress: i32) -> bool {
        let level = self.level_at(progress);
        level.is_some_and(|level| self.level_after(level.level).is_none())
    }

    /// How far somebody gets by this much who is this far, and to which levels. `None` when it comes to nothing.
    #[must_use]
    pub fn advance(&self, before: i32, by: i32) -> Option<(i32, Vec<Level>)> {
        let after = before.saturating_add(by.max(0));
        if after == before || self.is_done(before) {
            return None;
        }
        let from = self.level_at(before).map_or(i32::MIN, |level| level.level);
        let to = self.level_at(after).map_or(i32::MIN, |level| level.level);
        let levels = self.levels.values();
        let levels = levels.filter(|level| level.level > from && level.level <= to);
        Some((after, levels.copied().collect()))
    }

    /// The code of the badge for a level.
    #[must_use]
    pub fn badge(&self, level: i32) -> String {
        format!("{PREFIX}{}{level}", self.name)
    }

    /// Which level of this a badge is for, or `None` when it is for something else. A number that is too high to read is
    /// taken for 0.
    #[must_use]
    pub fn level_of(&self, code: &str) -> Option<i32> {
        let level = without(code, PREFIX)?;
        let level = without(level, &self.name)?;
        let is_number = !level.is_empty() && level.bytes().all(|byte| byte.is_ascii_digit());
        is_number.then(|| level.parse().unwrap_or(0))
    }
}

/// The rest of a text that begins with this, whether in small letters or not.
fn without<'a>(text: &'a str, start: &str) -> Option<&'a str> {
    let head = text.get(..start.len())?;
    head.eq_ignore_ascii_case(start)
        .then(|| text.get(start.len()..))
        .flatten()
}

/// The name of an achievement, of which the code of a badge may have been written.
#[must_use]
pub fn plain_name(name: &str) -> &str {
    without(name, PREFIX).unwrap_or(name)
}

/// All that can be achieved in the hotel.
#[derive(Debug, Clone, Default)]
pub struct Achievements(BTreeMap<String, Arc<Achievement>>);

impl Achievements {
    /// The one with this name.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&Arc<Achievement>> {
        self.0.get(name)
    }

    /// The one with this number.
    #[must_use]
    pub fn numbered(&self, id: i32) -> Option<&Arc<Achievement>> {
        self.0.values().find(|achievement| achievement.id == id)
    }

    /// Each of them, by their numbers.
    #[must_use]
    pub fn all(&self) -> Vec<&Arc<Achievement>> {
        let mut all: Vec<_> = self.0.values().collect();
        all.sort_by_key(|achievement| achievement.id);
        all
    }
}

impl FromIterator<Achievement> for Achievements {
    fn from_iter<T: IntoIterator<Item = Achievement>>(achievements: T) -> Self {
        let named = |achievement: Achievement| (achievement.name.clone(), Arc::new(achievement));
        Self(achievements.into_iter().map(named).collect())
    }
}

/// How far somebody is with everything.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Progress {
    /// With each achievement they have begun, by its name.
    pub of: BTreeMap<String, i32>,
    /// What was done for them while they were away, by the numbers of the achievements.
    pub waiting: Vec<i32>,
    /// On how many days in a row they had come by the last time.
    pub days_in_a_row: i32,
    /// For how many seconds they had been here by then.
    pub seconds_here: i64,
}

impl Progress {
    /// How far they are with one of them.
    #[must_use]
    pub fn with(&self, name: &str) -> i32 {
        self.of.get(name).copied().unwrap_or(0).max(0)
    }

    /// On how many days in a row they have come, now that they have. Days are counted as in Greenwich.
    #[must_use]
    pub const fn come_again(&self, last_here: i64, now: i64) -> i32 {
        const DAY: i64 = 86_400;
        let days = now.div_euclid(DAY) - last_here.div_euclid(DAY);
        let before = if self.days_in_a_row > 1 {
            self.days_in_a_row
        } else {
            1
        };
        match days {
            i64::MIN..=0 => before,
            1 => before.saturating_add(1),
            _ => 1,
        }
    }
}

/// What somebody is to get further by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Due {
    /// What they have just done.
    Now(Step),
    /// What was done for them while they were away.
    Waiting,
}

/// A badge somebody wears.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worn {
    /// At which place, from 1 up.
    pub slot: i32,
    /// Which.
    pub code: String,
    /// How many people have it.
    pub owners: i32,
}

/// The badge of a level somebody has got to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    /// The number it has as theirs. It is the same for every level.
    pub id: i32,
    /// Its code.
    pub code: String,
    /// How many people have it.
    pub owners: i32,
    /// The badges they wear, if this is one of them.
    pub worn: Vec<Worn>,
}

/// What somebody was paid: of what, how much, and what the books say of it.
pub type Payment = (Currency, i32, Booked);

/// Somebody has got further.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advance {
    /// How far they are.
    pub progress: i32,
    /// The levels they have got to by that.
    pub levels: Vec<Level>,
    /// What they were paid for those.
    pub paid: Vec<Payment>,
    /// How many points they have, and their badge, if they have got to a level.
    pub honours: Option<(i32, Badge)>,
}

#[cfg(test)]
mod tests {
    use super::{Achievement, Currency, Level, Progress, plain_name};

    fn walking() -> Achievement {
        let level = |(level, needed)| Level {
            level,
            reward: 10,
            currency: Currency::DUCKETS,
            points: 5,
            needed,
        };
        Achievement {
            id: 4,
            name: "Walk".to_owned(),
            category: "explore".to_owned(),
            subcategory: String::new(),
            state: 1,
            display: 0,
            levels: [(1, 2), (2, 5), (3, 9)]
                .map(level)
                .map(|level| (level.level, level))
                .into(),
        }
    }

    #[test]
    fn one_step_can_lead_past_more_than_one_level() {
        let walking = walking();
        let to = |before, by| {
            let (after, levels) = walking.advance(before, by)?;
            Some((after, levels.iter().map(|level| level.level).collect()))
        };
        assert_eq!(to(0, 1), Some((1, vec![])));
        assert_eq!(to(1, 1), Some((2, vec![1])));
        assert_eq!(to(1, 7), Some((8, vec![1, 2])));
        assert_eq!(to(8, i32::MAX), Some((i32::MAX, vec![3])));
        assert_eq!(to(9, 1), None, "there is nothing left");
        assert_eq!(to(3, 0), None);
    }

    #[test]
    fn a_level_that_is_missing_is_as_far_as_anybody_gets() {
        let mut walking = walking();
        walking.levels.remove(&2);
        assert!(walking.is_done(2));
        assert!(!walking.is_done(1));
        assert_eq!(
            walking.advance(1, 9).map(|(_, levels)| levels.len()),
            Some(2)
        );
    }

    #[test]
    fn a_badge_is_for_the_achievement_whose_whole_name_is_in_it() {
        let walking = walking();
        assert_eq!(walking.badge(3), "ACH_Walk3");
        assert_eq!(walking.level_of("ach_walk12"), Some(12));
        assert_eq!(walking.level_of("ACH_Walk"), None);
        assert_eq!(walking.level_of("ACH_WalkFar1"), None);
        assert_eq!(walking.level_of("ACH_Walk99999999999"), Some(0));
        assert_eq!((plain_name("Ach_Walk"), plain_name("é")), ("Walk", "é"));
    }

    #[test]
    fn whoever_misses_a_day_begins_again() {
        const DAY: i64 = 86_400;
        let known = Progress {
            days_in_a_row: 4,
            ..Progress::default()
        };
        assert_eq!(known.come_again(DAY + 5, DAY + 9), 4);
        assert_eq!(known.come_again(DAY - 1, DAY), 5);
        assert_eq!(known.come_again(DAY - 1, DAY * 2), 1);
        assert_eq!(Progress::default().come_again(DAY, DAY), 1);
        assert_eq!(Progress::default().come_again(DAY, DAY * 2), 2);
    }
}
