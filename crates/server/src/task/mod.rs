//! The tasks of the day: something to do so many times before midnight, for a reward somebody has to take.
//!
//! They are the same every day, and the day is that of Greenwich. What somebody has completed and not taken the reward for
//! they can still do so for the next seven days.
//!
//! Which there are is in `daily_tasks`, and how far people are in `users_daily_tasks`.

pub mod packet;
pub(crate) mod table;

use std::collections::BTreeMap;
use std::sync::Arc;

use polaris_game::{Exercise, Goal, Headway, OpenTo, TaskHeadway};

use crate::date::DateFormat;
use crate::prize::Reward;

const SECONDS_IN_A_DAY: i64 = 86_400;

/// For how many days somebody can take the reward for what they completed.
const DAYS_TO_TAKE: i64 = 7;

/// What clients read as "of an earlier day", in place of how much time there is left.
const NO_TIME: i64 = -1;

/// The day it is, counted from 1970.
#[must_use]
pub const fn day(now: i64) -> i64 {
    now.div_euclid(SECONDS_IN_A_DAY)
}

/// For how many seconds that day still lasts.
#[must_use]
pub const fn left(now: i64) -> i64 {
    SECONDS_IN_A_DAY - now.rem_euclid(SECONDS_IN_A_DAY)
}

/// Something to do today.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    /// Its number.
    pub id: i32,
    /// What clients look its words up by.
    pub code: String,
    /// What there is to do.
    pub goal: Goal,
    /// How many times.
    pub needed: i32,
    /// Whether it is the one the others lead up to.
    pub is_bonus: bool,
    /// What there is for it.
    pub reward: Reward,
    /// The page of the shop clients open for it.
    pub page: String,
    /// Which picture there is of it.
    pub image: String,
    /// The lower, the sooner it comes.
    pub order: i32,
    /// The rooms in which wired may get people further with it.
    pub open_to: OpenTo,
}

/// All there are, those with a bonus last.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tasks(Vec<Arc<Task>>);

impl FromIterator<Task> for Tasks {
    fn from_iter<I: IntoIterator<Item = Task>>(tasks: I) -> Self {
        let mut tasks: Vec<_> = tasks.into_iter().map(Arc::new).collect();
        tasks.sort_by_key(|task| (task.is_bonus, task.order, task.id));
        Self(tasks)
    }
}

/// What there is still to do for a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    /// To do it.
    #[default]
    Open,
    /// To take the reward.
    Completed,
    /// Nothing.
    Claimed,
}

impl Status {
    /// What it is stored and sent as.
    #[must_use]
    pub const fn get(self) -> u8 {
        match self {
            Self::Open => 0,
            Self::Completed => 1,
            Self::Claimed => 2,
        }
    }

    const fn new(number: i32) -> Self {
        match number {
            0 => Self::Open,
            1 => Self::Completed,
            _ => Self::Claimed,
        }
    }
}

/// How far somebody is with a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Effort {
    /// How many times they have done it.
    pub repeats: i32,
    /// What there is still to do.
    pub status: Status,
}

/// A task on some day. The day comes first.
pub type OnDay = (i64, i32);

/// How far somebody is with the tasks of today, and with those of the days before that they can take a reward for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Efforts(pub BTreeMap<OnDay, Effort>);

impl Efforts {
    /// What a room has to know of those of today.
    #[must_use]
    pub fn headway(&self, now: i64) -> Headway {
        let today = day(now);
        let efforts = self.0.range((today, i32::MIN)..=(today, i32::MAX));
        let tasks = efforts.map(|(&(_, task), effort)| {
            let how = TaskHeadway {
                repeats: effort.repeats,
                is_open: effort.status == Status::Open,
            };
            (task, how)
        });
        Headway {
            day: today,
            tasks: tasks.collect(),
            ..Headway::default()
        }
    }

    /// How far they are with this one.
    #[must_use]
    pub fn of(&self, at: OnDay) -> Effort {
        self.0.get(&at).copied().unwrap_or_default()
    }

    /// Those of the days before today that they can still take the reward for.
    fn untaken(&self, today: i64) -> impl Iterator<Item = (&OnDay, &Effort)> {
        let days = (today - DAYS_TO_TAKE, i32::MIN)..(today, i32::MIN);
        let efforts = self.0.range(days);
        efforts.filter(|(_, effort)| effort.status == Status::Completed)
    }

    /// Which one somebody means by this number. The tasks have the same numbers every day, so that those of an earlier day go
    /// by others.
    #[must_use]
    pub fn meant(&self, number: i32, today: i64) -> OnDay {
        let earlier = self.untaken(today).map(|(at, _)| *at);
        let mut earlier = earlier.filter(|&at| number_of(at) == i64::from(number));
        earlier.next().unwrap_or((today, number))
    }
}

/// The number that a task of an earlier day goes by.
const fn number_of((day, task): OnDay) -> i64 {
    task as i64 + 1_000_000 * (1 + day.rem_euclid(1000))
}

/// A task as somebody is shown it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown<'a> {
    /// The number it goes by.
    pub number: i64,
    /// Which it is.
    pub task: &'a Task,
    /// How far they are.
    pub effort: Effort,
    /// For how many seconds it can still be done.
    pub left: i64,
}

impl Tasks {
    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The one of this number.
    #[must_use]
    pub fn get(&self, id: i32) -> Option<&Arc<Task>> {
        self.0.iter().find(|task| task.id == id)
    }

    /// What rooms have to know of all of them.
    pub fn exercises(&self) -> impl Iterator<Item = Exercise> {
        self.0.iter().map(|task| Exercise {
            id: task.id,
            code: task.code.clone(),
            needed: task.needed,
            open_to: task.open_to.clone(),
        })
    }

    /// Those for which there is this to do.
    pub fn with(&self, goal: Goal) -> impl Iterator<Item = &Arc<Task>> {
        self.0.iter().filter(move |task| task.goal == goal)
    }

    /// Everything somebody is shown: what there is to do today, and what they can still take the reward for.
    #[must_use]
    pub fn list(&self, efforts: &Efforts, now: i64) -> Vec<Shown<'_>> {
        let today = day(now);
        let of_today = self.0.iter().map(|task| show(task, efforts, now));
        let earlier = efforts.untaken(today).filter_map(|(at, effort)| {
            Some(Shown {
                number: number_of(*at),
                task: self.get(at.1)?,
                effort: *effort,
                left: NO_TIME,
            })
        });
        of_today.chain(earlier).collect()
    }
}

/// One of today as somebody is shown it.
#[must_use]
pub fn show<'a>(task: &'a Task, efforts: &Efforts, now: i64) -> Shown<'a> {
    Shown {
        number: task.id.into(),
        task,
        effort: efforts.of((day(now), task.id)),
        left: left(now),
    }
}

/// What the reward for a task of some day is in the books as.
#[must_use]
pub fn name_of_reward(user: i32, (day, task): OnDay) -> String {
    let date = DateFormat::new("yyyy-MM-dd").write(day.saturating_mul(SECONDS_IN_A_DAY), "UTC");
    format!("daily_task:{user}:{date}:{task}")
}

#[cfg(test)]
mod tests {
    use super::{Effort, Efforts, Status, name_of_reward};

    #[test]
    fn a_reward_can_be_taken_for_seven_days() {
        let completed = Effort {
            repeats: 2,
            status: Status::Completed,
        };
        let taken = Effort {
            status: Status::Claimed,
            ..completed
        };
        let efforts = [
            ((92, 1), completed),
            ((93, 1), completed),
            ((99, 1), taken),
            ((99, 2), completed),
            ((100, 2), completed),
        ];
        let efforts = Efforts(efforts.into_iter().collect());
        let untaken: Vec<_> = efforts.untaken(100).map(|(at, _)| *at).collect();
        assert_eq!(untaken, [(93, 1), (99, 2)]);
        assert_eq!(efforts.meant(100_000_002, 100), (99, 2));
        assert_eq!(efforts.meant(2, 100), (100, 2));
        assert_eq!(efforts.meant(93_000_001, 100), (100, 93_000_001));
    }

    #[test]
    fn a_reward_goes_by_the_day_it_is_for() {
        assert_eq!(name_of_reward(7, (20_450, 3)), "daily_task:7:2025-12-28:3");
    }
}
