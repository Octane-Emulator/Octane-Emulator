//! Levels that somebody reaches with the points a variable counts.
//!
//! An extra that lies with the box that makes the variable says how many points each level takes, and which
//! variables there are besides it that say how far somebody has got. Nobody has those by themselves: they are
//! worked out of the points.

use std::collections::BTreeMap;
use std::fmt;

use crate::furniture::wired::letters::cut;

/// The most levels there can be.
const MOST: i32 = 10_000;

/// How many there are unless somebody says otherwise.
const USUAL_MOST: i32 = 50;

/// How many points it takes to the next, or to the second.
const USUAL_STEP: i32 = 100;

/// By how many hundredths more it takes to each after that.
const USUAL_GROWTH: i32 = 20;

/// How long a list of levels can be, in the client's units.
const LONGEST_LIST: usize = 4_096;

/// How many points each level takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rise {
    /// As many more as the one before.
    #[default]
    Steady,
    /// More than the one before did, by the same share each time.
    Growing,
    /// Those of a list, and what is in between those of the levels it does not have.
    Listed,
}

impl Rise {
    /// The one with a number as it is stored.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            2 => Self::Growing,
            3 => Self::Listed,
            _ => Self::Steady,
        }
    }

    /// The one the client knows by a number.
    #[must_use]
    pub const fn sent(number: i32) -> Self {
        match number {
            0 => Self::Listed,
            2 => Self::Growing,
            _ => Self::Steady,
        }
    }

    /// The number it is stored by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Steady => 1,
            Self::Growing => 2,
            Self::Listed => 3,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn on_the_wire(self) -> i32 {
        match self {
            Self::Listed => 0,
            Self::Steady => 1,
            Self::Growing => 2,
        }
    }
}

/// How levels are set. What does not matter to the way they rise is remembered all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ladder {
    /// How they rise.
    pub rise: Rise,
    /// How many points each takes if they rise steadily.
    pub step: i32,
    /// How many there are, unless they are listed.
    pub most: i32,
    /// How many points the second takes if they grow.
    pub first: i32,
    /// By how many hundredths more each after that takes.
    pub growth: i32,
    /// The levels and their points, one on each line.
    pub list: String,
}

impl Default for Ladder {
    fn default() -> Self {
        Self {
            rise: Rise::default(),
            step: USUAL_STEP,
            most: USUAL_MOST,
            first: USUAL_STEP,
            growth: USUAL_GROWTH,
            list: String::new(),
        }
    }
}

impl Ladder {
    /// The same with numbers there can be.
    fn settled(self) -> Self {
        let positive = |number: i32, otherwise| if number > 0 { number } else { otherwise };
        let list = self.list.replace('\r', "");
        Self {
            step: positive(self.step, USUAL_STEP),
            most: positive(self.most, USUAL_MOST).min(MOST),
            first: positive(self.first, USUAL_STEP),
            growth: self.growth.max(0),
            list: cut(&list, LONGEST_LIST),
            ..self
        }
    }

    /// The levels, and how many points each takes in all.
    fn rungs(&self) -> Vec<Rung> {
        match self.rise {
            Rise::Steady => {
                let rung = |level: i32| Rung {
                    level,
                    points: self.step.saturating_mul(level - 1),
                };
                (1..=self.most).map(rung).collect()
            }
            Rise::Growing => {
                let mut points = 0_i64;
                let mut more = self.first;
                let first = Rung {
                    level: 1,
                    points: 0,
                };
                let others = (2..=self.most).map(|level| {
                    points += i64::from(more);
                    more = share(more, self.growth);
                    Rung {
                        level,
                        points: i32::try_from(points).unwrap_or(i32::MAX),
                    }
                });
                std::iter::once(first).chain(others).collect()
            }
            Rise::Listed => self.listed(),
        }
    }

    /// The levels of the list and those between them. The first takes nothing unless it is listed.
    fn listed(&self) -> Vec<Rung> {
        let mut known = BTreeMap::from([(1, 0)]);
        for line in self.list.split('\n').map(str::trim) {
            let Some((level, points)) = line.split_once('=').or_else(|| line.split_once(','))
            else {
                continue;
            };
            let number = |text: &str| text.trim().parse::<i32>().ok();
            if let (Some(level @ 1..=MOST), Some(points @ 0..)) = (number(level), number(points)) {
                known.insert(level, points);
            }
        }
        let mut rungs: Vec<Rung> = Vec::new();
        for (level, points) in known {
            if let Some(&last) = rungs.last() {
                rungs.extend((last.level + 1..level).map(|between| Rung {
                    level: between,
                    points: last.on_the_way_to(level, points, between),
                }));
            }
            rungs.push(Rung { level, points });
        }
        rungs
    }
}

/// A number and so many hundredths of it, to the nearest whole one.
fn share(number: i32, more: i32) -> i32 {
    let hundredths = i64::from(number) * (100 + i64::from(more));
    i32::try_from((hundredths + 50).div_euclid(100)).unwrap_or(i32::MAX)
}

/// A level, and how many points it takes in all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rung {
    level: i32,
    points: i32,
}

impl Rung {
    /// How many points a level takes that is between this one and another.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "it is between two numbers that fit, and rounded"
    )]
    fn on_the_way_to(self, level: i32, points: i32, between: i32) -> i32 {
        let way = f64::from(between - self.level) / f64::from(level - self.level);
        let points = f64::from(self.points) + f64::from(points - self.points) * way;
        (points + 0.5).floor() as i32
    }
}

/// What there is to know of how far somebody has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Progress {
    level: i32,
    points: i32,
    /// The points since the level was reached, and the share of those to the next in hundredths.
    since: i32,
    share: i32,
    /// The points the next level takes in all, and how many are missing.
    next: i32,
    missing: i32,
    is_highest: bool,
    highest: i32,
}

/// How far somebody has got, as it is shown beside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Standing {
    /// Their level, and the last there is.
    pub(crate) level: i32,
    pub(crate) highest: i32,
    /// The points since they have reached it, and those to the next.
    pub(crate) since: i32,
    pub(crate) missing: i32,
    /// Whether there is no next.
    pub(crate) is_highest: bool,
}

/// The variables that are worked out of points, by the number of their bit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reckoned {
    Level,
    Points,
    Since,
    Share,
    Next,
    Missing,
    IsHighest,
    Highest,
}

impl Reckoned {
    const ALL: [Self; 8] = [
        Self::Level,
        Self::Points,
        Self::Since,
        Self::Share,
        Self::Next,
        Self::Missing,
        Self::IsHighest,
        Self::Highest,
    ];

    fn of(number: u8) -> Option<Self> {
        Self::ALL.get(usize::from(number)).copied()
    }

    /// What it is called after the variable it is worked out of.
    const fn name(self) -> &'static str {
        match self {
            Self::Level => "current_level",
            Self::Points => "current_xp",
            Self::Since => "progress",
            Self::Share => "progress_percentage",
            Self::Next => "xp_required",
            Self::Missing => "xp_remaining",
            Self::IsHighest => "is_maxed",
            Self::Highest => "max_level",
        }
    }
}

/// Levels as a box sets them.
#[derive(Clone, PartialEq, Eq)]
pub struct Levels {
    ladder: Ladder,
    /// Which variables there are, with a bit for each.
    parts: u8,
    rungs: Vec<Rung>,
    /// Whether none takes fewer points than the one before, which a list can say.
    is_rising: bool,
}

/// Without the levels, of which there can be thousands.
impl fmt::Debug for Levels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Levels")
            .field("ladder", &self.ladder)
            .field("parts", &self.parts)
            .finish_non_exhaustive()
    }
}

impl Default for Levels {
    fn default() -> Self {
        Self::new(Ladder::default(), u8::MAX)
    }
}

impl Levels {
    /// The variables there are where nobody has said which: the level and the points.
    pub const USUAL_PARTS: u8 = 0b11;

    /// Levels that rise in some way, with the variables a bit is set for.
    #[must_use]
    pub fn new(ladder: Ladder, parts: u8) -> Self {
        let ladder = ladder.settled();
        let rungs = ladder.rungs();
        Self {
            is_rising: rungs.is_sorted_by_key(|rung| rung.points),
            rungs,
            ladder,
            parts,
        }
    }

    /// The levels of a list and nothing else, or the usual ones if there is nothing on it.
    #[must_use]
    pub fn listed(list: &str) -> Self {
        let ladder = if list.trim().is_empty() {
            Ladder::default()
        } else {
            Ladder {
                rise: Rise::Listed,
                list: list.to_owned(),
                ..Ladder::default()
            }
        };
        Self::new(ladder, Self::USUAL_PARTS)
    }

    /// How they are set.
    #[must_use]
    pub const fn ladder(&self) -> &Ladder {
        &self.ladder
    }

    /// Which variables there are, with a bit for each.
    #[must_use]
    pub const fn parts(&self) -> u8 {
        self.parts
    }

    /// The numbers of those there are.
    pub(super) fn numbers(&self) -> impl Iterator<Item = u8> {
        (0_u8..).zip(Reckoned::ALL).filter_map(|(number, _)| {
            let has_it = self.parts & (1 << number) != 0;
            has_it.then_some(number)
        })
    }

    /// What one is called after the variable it is worked out of.
    pub(super) fn name(part: u8) -> &'static str {
        Reckoned::of(part).map_or("value", Reckoned::name)
    }

    /// Whether one is only there or not, and no number.
    pub(super) fn is_a_sign(part: u8) -> bool {
        Reckoned::of(part) == Some(Reckoned::IsHighest)
    }

    /// Whether one can be set, which sets the points.
    pub(super) fn can_be_set(part: u8) -> bool {
        Reckoned::of(part) == Some(Reckoned::Points)
    }

    /// What one is for so many points. A sign is there as one.
    pub(super) fn value(&self, part: u8, points: i32) -> Option<i32> {
        let progress = self.progress(points);
        Some(match Reckoned::of(part)? {
            Reckoned::Level => progress.level,
            Reckoned::Points => progress.points,
            Reckoned::Since => progress.since,
            Reckoned::Share => progress.share,
            Reckoned::Next => progress.next,
            Reckoned::Missing => progress.missing,
            Reckoned::IsHighest => return progress.is_highest.then_some(1),
            Reckoned::Highest => progress.highest,
        })
    }

    /// How far so many points get somebody.
    pub(super) fn standing(&self, points: i32) -> Standing {
        let progress = self.progress(points);
        Standing {
            level: progress.level,
            highest: progress.highest,
            since: progress.since,
            missing: progress.missing,
            is_highest: progress.is_highest,
        }
    }

    /// The points somebody has once they are set to so many: no more than the last level takes.
    pub(super) fn limited(&self, points: i32) -> i32 {
        let most = self.rungs.last().map_or(0, |last| last.points);
        points.min(most).max(0)
    }

    /// The place of the first level that takes more points.
    fn first_above(&self, points: i32) -> usize {
        if self.is_rising {
            return self.rungs.partition_point(|rung| rung.points <= points);
        }
        let first = self.rungs.iter().position(|rung| points < rung.points);
        first.unwrap_or(self.rungs.len())
    }

    /// How far so many points get. Whoever is at the last level has as many as that takes, and nothing more
    /// to do.
    fn progress(&self, points: i32) -> Progress {
        let points = points.max(0);
        let highest = self.rungs.last().map_or(1, |last| last.level);
        let next = self.first_above(points);
        let reached = next.checked_sub(1).and_then(|last| self.rungs.get(last));
        let reached = reached.copied().unwrap_or(Rung {
            level: 1,
            points: 0,
        });
        let next = self.rungs.get(next);
        let Some(next) = next.filter(|_| reached.level < highest) else {
            return Progress {
                level: reached.level,
                points: reached.points,
                is_highest: true,
                highest,
                ..Progress::default()
            };
        };
        let since = (points - reached.points).max(0);
        let whole = (next.points - reached.points).max(0);
        let share = (i64::from(since) * 100).checked_div(whole.into());
        let share = share.map_or(100, |share| share.clamp(0, 100));
        Progress {
            level: reached.level,
            points,
            since,
            share: i32::try_from(share).unwrap_or(100),
            next: next.points,
            missing: (next.points - points).max(0),
            is_highest: false,
            highest,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Ladder, Levels, Rise};

    fn all(levels: &Levels, points: i32) -> Vec<Option<i32>> {
        (0..8).map(|part| levels.value(part, points)).collect()
    }

    #[test]
    fn whoever_is_at_the_last_level_has_nothing_more_to_do() {
        let levels = Levels::new(
            Ladder {
                step: 100,
                most: 3,
                ..Ladder::default()
            },
            u8::MAX,
        );
        let some = [1, 50, 50, 50, 100, 50].map(Some);
        assert_eq!(all(&levels, 50), [&some[..], &[None, Some(3)]].concat());
        let last = [3, 200, 0, 0, 0, 0, 1, 3].map(Some);
        assert_eq!(all(&levels, 1_200), last);
        assert_eq!(levels.limited(250), 200);
        assert_eq!(levels.limited(-1), 0);
    }

    #[test]
    fn levels_that_are_not_listed_are_in_between() {
        let list = "1=10\n4 = 20\nciao\n0=5\n99999=1\n6,30".to_owned();
        let levels = Levels::new(
            Ladder {
                rise: Rise::Listed,
                list,
                ..Ladder::default()
            },
            u8::MAX,
        );
        let points: Vec<i32> = levels.rungs.iter().map(|rung| rung.points).collect();
        assert_eq!(points, [10, 13, 17, 20, 25, 30]);
        // Not even the first is reached, and yet nobody is at none.
        assert_eq!(levels.value(0, 5), Some(1));
    }

    #[test]
    fn levels_that_grow_take_more_each_time() {
        let ladder = Ladder {
            rise: Rise::Growing,
            first: 10,
            growth: 25,
            most: 4,
            ..Ladder::default()
        };
        let levels = Levels::new(ladder, u8::MAX);
        let points: Vec<i32> = levels.rungs.iter().map(|rung| rung.points).collect();
        // Twelve and a half are thirteen.
        assert_eq!(points, [0, 10, 23, 39]);
    }
}
