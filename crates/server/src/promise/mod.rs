//! Promises to get to the next level of an achievement in time, which somebody makes on a statue of theirs.
//!
//! There is one to a statue, in `achievement_resolutions`. The statue itself only shows what became of it: see
//! [`Engraving`].

pub mod packet;
pub(crate) mod table;

use std::collections::BTreeMap;
use std::sync::Arc;

use polaris_game::furniture::Engraving;

use crate::achievement::{Achievement, Achievements, Progress};
use crate::date::DateFormat;

/// Somebody has promised to get to a level of an achievement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Promise {
    /// The statue it is on.
    pub item: i32,
    /// Who.
    pub user: i32,
    /// The number of the achievement.
    pub achievement: i32,
    /// The level.
    pub level: i32,
    /// The badge of that level.
    pub badge: String,
    /// When they did, in seconds since 1970.
    pub since: i64,
    /// Until when they have to be at it.
    pub until: i64,
    /// When they were, or 0.
    pub kept_at: i64,
}

impl Promise {
    /// Whether they have kept it.
    #[must_use]
    pub const fn is_kept(&self) -> bool {
        self.kept_at > 0
    }

    /// Whether it is too late to keep it.
    #[must_use]
    pub const fn is_broken(&self, now: i64) -> bool {
        !self.is_kept() && self.until > 0 && now >= self.until
    }

    /// What is on the statue of it, for somebody of this name in a hotel that is in this part of the world.
    #[must_use]
    pub fn engraving(&self, owner: &str, now: i64, timezone: &str) -> Engraving {
        let (outcome, day) = if self.is_kept() {
            (Engraving::KEPT, self.kept_at)
        } else if self.is_broken(now) {
            (Engraving::BROKEN, self.since)
        } else {
            (Engraving::OPEN, self.since)
        };
        Engraving {
            outcome,
            badge: self.badge.clone(),
            owner: owner.to_owned(),
            date: DateFormat::new("d-M-yyyy").write(day, timezone),
            until: i32::try_from(self.until).unwrap_or(i32::MAX),
        }
    }
}

/// An achievement somebody may promise to get further with, if nothing is against it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Which.
    pub achievement: Arc<Achievement>,
    /// The level they are at.
    pub at: i32,
    /// The level they would have to get to, or the one they are at if there is none after it.
    pub to: i32,
    /// Why they may not: the client's number for that, or 0.
    pub obstacle: i32,
}

impl Candidate {
    /// They have got to all levels of it.
    pub const DONE: i32 = 1;
    /// They have promised it on another statue.
    pub const TAKEN: i32 = 2;
}

/// The achievements somebody has begun, by their numbers. `taken` are those they have promised already.
#[must_use]
pub fn candidates(known: &Achievements, progress: &Progress, taken: &[i32]) -> Vec<Candidate> {
    let begun = known.all().into_iter();
    let begun = begun.filter(|achievement| progress.of.contains_key(&achievement.name));
    let candidate = |achievement: &Arc<Achievement>| {
        let at = achievement.level_at(progress.with(&achievement.name));
        let at = at.map_or(0, |level| level.level);
        let next = achievement.level_after(at);
        Candidate {
            achievement: Arc::clone(achievement),
            at,
            to: next.map_or(at, |level| level.level),
            obstacle: match next {
                None => Candidate::DONE,
                Some(_) if taken.contains(&achievement.id) => Candidate::TAKEN,
                Some(_) => 0,
            },
        }
    };
    begun.map(candidate).collect()
}

/// Somebody looks at a statue, and may promise something on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// Which.
    pub item: i32,
    /// Who.
    pub user: i32,
    /// At which level they are of what they have begun, by the numbers of the achievements.
    pub levels: BTreeMap<i32, i32>,
    /// What they promise if there is nothing on it, and they have not promised it elsewhere.
    pub promise: Option<Promise>,
    /// When, in seconds since 1970.
    pub now: i64,
}

/// What there is on a statue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    /// This promise.
    Promise(Promise),
    /// None. These achievements they have promised to get further with on others.
    Nothing(Vec<i32>),
}

/// A promise that was just kept, and its statue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    /// The promise.
    pub promise: Promise,
    /// What sort of furniture the statue is.
    pub article: i32,
    /// The room it is in, or 0.
    pub room: i32,
}

#[cfg(test)]
mod tests {
    use super::{Engraving, Promise, candidates};
    use crate::achievement::{Achievement, Achievements, Level, Progress};
    use crate::purse::Currency;

    #[test]
    fn a_statue_says_what_became_of_a_promise_and_when() {
        let open = Promise {
            item: 1,
            user: 2,
            achievement: 3,
            level: 2,
            badge: "ACH_Walk2".to_owned(),
            since: 86_400 * 2,
            until: 86_400 * 9,
            kept_at: 0,
        };
        let on = |promise: &Promise, now| {
            let Engraving { outcome, date, .. } = promise.engraving("ada", now, "UTC");
            (outcome, date)
        };
        assert_eq!(on(&open, 86_400 * 8), (1, "3-1-1970".to_owned()));
        assert_eq!(on(&open, 86_400 * 9), (3, "3-1-1970".to_owned()));
        let kept = Promise {
            kept_at: 86_400 * 4,
            ..open
        };
        assert_eq!(on(&kept, 86_400 * 9), (2, "5-1-1970".to_owned()));
    }

    #[test]
    fn only_what_somebody_has_begun_can_be_promised() {
        let made = |id, name: &str| Achievement {
            id,
            name: name.to_owned(),
            category: String::new(),
            subcategory: String::new(),
            state: 1,
            display: 0,
            levels: [(1, 2), (2, 5)]
                .map(|(level, needed)| Level {
                    level,
                    reward: 0,
                    currency: Currency::CREDITS,
                    points: 0,
                    needed,
                })
                .map(|level| (level.level, level))
                .into(),
        };
        let known: Achievements = [(4, "A"), (3, "B"), (2, "C"), (1, "D")]
            .map(|(id, name)| made(id, name))
            .into_iter()
            .collect();
        let progress = Progress {
            of: [("A", 1), ("B", 9), ("C", 2)]
                .map(|(name, far)| (name.to_owned(), far))
                .into(),
            ..Progress::default()
        };
        let all: Vec<_> = candidates(&known, &progress, &[2, 3])
            .iter()
            .map(|one| (one.achievement.id, one.at, one.to, one.obstacle))
            .collect();
        assert_eq!(all, [(2, 1, 2, 2), (3, 2, 2, 1), (4, 0, 1, 0)]);
    }
}
