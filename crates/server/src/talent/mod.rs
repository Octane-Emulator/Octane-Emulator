//! Talents: what somebody becomes in the hotel, a citizen or a helper, by getting far enough with some achievements.
//!
//! Each [`Track`] has levels, and each level tasks: an achievement, and the level of it that somebody has to be at. Whoever has done all
//! tasks of a level gets to it, if they have got to all levels before it, and is rewarded for it.

pub mod packet;
pub(crate) mod table;

use std::sync::Arc;

use crate::achievement::{Achievement, Achievements, Progress, plain_name};
use crate::club::{Joining, Membership};
use crate::furniture::{Catalogue, StoredItem};
use crate::shop::NewBadge;

/// What somebody can become.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Track {
    /// A citizen of the hotel.
    Citizenship,
    /// Somebody who helps others.
    Helper,
}

impl Track {
    /// Both of them.
    pub const ALL: [Self; 2] = [Self::Citizenship, Self::Helper];

    /// What clients and the database call it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Citizenship => "citizenship",
            Self::Helper => "helper",
        }
    }

    /// The one of this name, in whatever letters.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim();
        let is_it = |track: &Self| track.name().eq_ignore_ascii_case(name);
        Self::ALL.into_iter().find(is_it)
    }
}

/// At which level of each track somebody is. They are at -1 before the first, which is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Standing {
    /// As a citizen.
    pub citizen: i32,
    /// As a helper.
    pub helper: i32,
}

impl Default for Standing {
    fn default() -> Self {
        Self {
            citizen: -1,
            helper: -1,
        }
    }
}

impl Standing {
    /// At which level of a track they are.
    #[must_use]
    pub const fn on(self, track: Track) -> i32 {
        match track {
            Track::Citizenship => self.citizen,
            Track::Helper => self.helper,
        }
    }

    /// The higher of the two.
    #[must_use]
    pub fn highest(self) -> i32 {
        self.citizen.max(self.helper)
    }

    /// Puts them at a level.
    pub const fn put(&mut self, track: Track, level: i32) {
        match track {
            Track::Citizenship => self.citizen = level,
            Track::Helper => self.helper = level,
        }
    }
}

/// A level of a track as the database has it, where all that is more than one thing is a list with commas.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoredLevel {
    /// The name of the track.
    pub track: String,
    /// Which level.
    pub level: i32,
    /// The achievements, by their numbers or their names.
    pub achievements: String,
    /// The level of each that somebody has to be at.
    pub levels: String,
    /// The furniture they get for it, by its numbers.
    pub furniture: String,
    /// What they may do from then on.
    pub perks: String,
    /// The badges they get.
    pub badges: String,
    /// For how many days they are in the club.
    pub club_days: i32,
}

/// Something that has to be done for a level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// What is counted.
    pub achievement: Arc<Achievement>,
    /// The level of it that somebody has to be at.
    pub level: i32,
}

impl Task {
    /// How far somebody has to be, if there is such a level.
    #[must_use]
    pub fn needed(&self) -> Option<i32> {
        let level = self.achievement.levels.get(&self.level);
        level.map(|level| level.needed)
    }

    /// Whether somebody has done it.
    #[must_use]
    pub fn is_done(&self, progress: &Progress) -> bool {
        let far = progress.with(&self.achievement.name);
        self.needed().is_some_and(|needed| far >= needed)
    }
}

/// A level of a track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Level {
    /// Which, from 0 up.
    pub level: i32,
    /// What has to be done for it.
    pub tasks: Vec<Task>,
    /// Whether a task is of no achievement there is. Nobody gets to such a level.
    pub is_out_of_reach: bool,
    /// The furniture somebody gets for it: its numbers and what it is called.
    pub furniture: Vec<(i32, String)>,
    /// What they may do from then on.
    pub perks: Vec<String>,
    /// The badges they get.
    pub badges: Vec<String>,
    /// For how many days they are in the club.
    pub club_days: i32,
}

/// What a list with commas has in it. Java leaves out what is empty at the end of one.
fn parts(list: &str) -> Vec<&str> {
    let list = list.trim_end_matches(',');
    list.split(',').collect()
}

impl Level {
    fn of(stored: &StoredLevel, achievements: &Achievements, catalogue: &Catalogue) -> Self {
        let mut made = Self {
            level: stored.level,
            tasks: Vec::new(),
            is_out_of_reach: false,
            furniture: Vec::new(),
            perks: Vec::new(),
            badges: Vec::new(),
            club_days: stored.club_days,
        };
        let (names, levels) = (parts(&stored.achievements), parts(&stored.levels));
        let is_even = names.len() == levels.len();
        made.is_out_of_reach = !is_even;
        for (name, level) in names.iter().zip(&levels).filter(|_| is_even) {
            let (name, level) = (name.trim(), level.trim());
            if name.is_empty() || level.is_empty() {
                continue;
            }
            let is_number = name.bytes().all(|byte| byte.is_ascii_digit());
            let achievement = if is_number {
                name.parse().ok().and_then(|id| achievements.numbered(id))
            } else {
                achievements.named(plain_name(name))
            };
            if let (Some(achievement), Ok(level)) = (achievement, level.parse()) {
                made.tasks
                    .retain(|task| task.achievement.id != achievement.id);
                made.tasks.push(Task {
                    achievement: Arc::clone(achievement),
                    level,
                });
            } else {
                made.is_out_of_reach = true;
            }
        }
        if made.is_out_of_reach {
            let (track, level) = (&stored.track, stored.level);
            tracing::error!(track, level, "a level that nobody can get to");
        }
        for piece in parts(&stored.furniture) {
            let piece = piece.trim();
            let article = piece.parse().ok().and_then(|id| catalogue.article(id));
            if let Some(article) = article {
                let definition = &article.definition;
                let piece = (definition.id, definition.name.clone());
                if !made.furniture.contains(&piece) {
                    made.furniture.push(piece);
                }
            } else if !piece.is_empty() {
                let level = stored.level;
                tracing::error!(piece, level, "there is no such reward for a level");
            }
        }
        let texts = |list: &str| match list {
            "" => Vec::new(),
            list => parts(list).into_iter().map(str::to_owned).collect(),
        };
        made.perks = texts(&stored.perks);
        made.badges = texts(&stored.badges);
        made
    }

    fn is_reached(&self, progress: &Progress) -> bool {
        !self.is_out_of_reach && self.tasks.iter().all(|task| task.is_done(progress))
    }

    /// Whether somebody may trade from then on.
    #[must_use]
    pub fn lets_trade(&self) -> bool {
        self.perks
            .iter()
            .any(|perk| perk.eq_ignore_ascii_case("TRADE"))
    }
}

/// All levels of both tracks.
#[derive(Debug, Clone, Default)]
pub struct Talents {
    citizen: Vec<Level>,
    helper: Vec<Level>,
}

impl Talents {
    /// Those the database has, lowest first, of these achievements and with this furniture.
    #[must_use]
    pub fn new(stored: &[StoredLevel], known: &Achievements, catalogue: &Catalogue) -> Self {
        let mut talents = Self::default();
        for stored in stored {
            let Some(track) = Track::named(&stored.track) else {
                continue;
            };
            let level = Level::of(stored, known, catalogue);
            let levels = match track {
                Track::Citizenship => &mut talents.citizen,
                Track::Helper => &mut talents.helper,
            };
            // Of two that are the same the last counts.
            if let Some(same) = levels.iter_mut().find(|other| other.level == level.level) {
                *same = level;
            } else {
                levels.push(level);
            }
        }
        talents
    }

    /// The levels of a track, lowest first.
    #[must_use]
    pub fn of(&self, track: Track) -> &[Level] {
        match track {
            Track::Citizenship => &self.citizen,
            Track::Helper => &self.helper,
        }
    }

    /// The highest level of a track. A track without any is said to have four.
    #[must_use]
    pub fn highest(&self, track: Track) -> i32 {
        let levels = self.of(track).iter().map(|level| level.level);
        levels.max().map_or(4, |highest| highest.max(0))
    }

    /// The levels somebody has got to who is at this one, if any.
    #[must_use]
    pub fn earned(&self, track: Track, from: i32, progress: &Progress) -> Vec<&Level> {
        let levels = self.of(track).iter();
        let reached = levels.take_while(|level| level.is_reached(progress));
        reached.filter(|level| level.level > from).collect()
    }
}

/// Somebody is to be rewarded for the levels they have got to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Climb {
    /// Who.
    pub user: i32,
    /// On which track.
    pub track: Track,
    /// At which level they were.
    pub from: i32,
    /// At which they are now.
    pub to: i32,
    /// Whether they may trade from now on.
    pub lets_trade: bool,
    /// The furniture they get.
    pub furniture: Vec<i32>,
    /// The badges they get, unless they have them.
    pub badges: Vec<String>,
    /// How long they are in the club for it.
    pub joining: Option<Joining>,
}

/// What somebody was given for levels they have got to.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Rewards {
    /// The furniture.
    pub furniture: Vec<StoredItem>,
    /// The badges they did not have.
    pub badges: Vec<NewBadge>,
    /// How they stand with the club, and whether they were not in it before.
    pub club: Option<(Membership, bool)>,
}

#[cfg(test)]
mod tests {
    use super::{Level, StoredLevel, Talents, Track};
    use crate::achievement::{Achievement, Achievements, Level as Step, Progress};
    use crate::furniture::Catalogue;
    use crate::purse::Currency;

    fn known() -> Achievements {
        let made = |id, name: &str| Achievement {
            id,
            name: name.to_owned(),
            category: String::new(),
            subcategory: String::new(),
            state: 1,
            display: 0,
            levels: [(1, 2), (2, 5)]
                .map(|(level, needed)| Step {
                    level,
                    reward: 0,
                    currency: Currency::CREDITS,
                    points: 0,
                    needed,
                })
                .map(|level| (level.level, level))
                .into(),
        };
        [made(4, "Walk"), made(5, "Talk")].into_iter().collect()
    }

    fn stored(level: i32, achievements: &str, levels: &str) -> StoredLevel {
        StoredLevel {
            track: "citizenship".to_owned(),
            level,
            achievements: achievements.to_owned(),
            levels: levels.to_owned(),
            ..StoredLevel::default()
        }
    }

    fn earned(levels: &[StoredLevel], from: i32, (walk, talk): (i32, i32)) -> Vec<i32> {
        let talents = Talents::new(levels, &known(), &Catalogue::default());
        let of = [("Walk", walk), ("Talk", talk)];
        let progress = Progress {
            of: of.map(|(name, far)| (name.to_owned(), far)).into(),
            ..Progress::default()
        };
        let earned = talents.earned(Track::Citizenship, from, &progress);
        earned.into_iter().map(|level| level.level).collect()
    }

    #[test]
    fn somebody_gets_to_a_level_once_they_have_done_all_before_it() {
        let levels = [
            stored(0, "", ""),
            stored(1, "4", "1"),
            stored(2, "ACH_Walk, Talk", "1, 2"),
            stored(3, "Talk", "1"),
        ];
        assert_eq!(earned(&levels, -1, (0, 9)), [0]);
        assert_eq!(earned(&levels, -1, (2, 4)), [0, 1]);
        assert_eq!(earned(&levels, 1, (2, 5)), [2, 3]);
        assert_eq!(earned(&levels, 3, (2, 5)), [0; 0]);
    }

    #[test]
    fn nobody_gets_to_a_level_with_a_task_that_makes_no_sense() {
        for (achievements, levels) in [
            ("4,99", "1,1"),
            ("4,5", "1"),
            ("Fly", "1"),
            ("4", "3"),
            ("4", "x"),
        ] {
            let levels = [stored(0, "", ""), stored(1, achievements, levels)];
            assert_eq!(earned(&levels, -1, (9, 9)), [0], "{achievements}");
        }
        // Nothing is asked for a task without a level.
        assert_eq!(earned(&[stored(1, "4, ", " ,1")], -1, (0, 0)), [1]);
    }

    #[test]
    fn a_level_that_is_there_twice_is_what_the_last_says() {
        let levels = [
            stored(0, "4", "1"),
            StoredLevel {
                perks: "trade,X".to_owned(),
                ..stored(0, "", "")
            },
        ];
        let talents = Talents::new(&levels, &known(), &Catalogue::default());
        let of = talents.of(Track::Citizenship);
        assert_eq!(of.iter().map(Level::lets_trade).collect::<Vec<_>>(), [true]);
        assert_eq!(talents.highest(Track::Citizenship), 0);
        assert_eq!(talents.highest(Track::Helper), 4);
    }
}
