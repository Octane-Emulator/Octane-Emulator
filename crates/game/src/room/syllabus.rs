//! The quests and the tasks of the day, as far as boxes of wired ask for them.
//!
//! The hotel knows which there are and how far everybody is, and hands both to its rooms: a [`Syllabus`] with how a room is
//! set, and the [`Headway`] of somebody when they come in and whenever it changes. So a box can ask in the middle of a stack.
//! If one gets somebody further the room works out what comes of that, goes by it at once and [says so](PursuitDeed). The
//! hotel then does it by its own rules, rewards included, and tells the room how far they are.
//!
//! Wired may only do something with a quest or a task that is there for it, and only in the rooms it names. All others it
//! can ask for: no room can hand out what the hotel gives for its quests.

use std::collections::{BTreeMap, BTreeSet};

use crate::furniture::wired::{Aim, Held, Pursuit};

const SECONDS_IN_A_DAY: i64 = 86_400;

/// The day it is in Greenwich, counted from 1970.
pub(super) const fn day(now: i64) -> i64 {
    now.div_euclid(SECONDS_IN_A_DAY)
}

fn seconds(time: i64) -> i32 {
    i32::try_from(time).unwrap_or(i32::MAX)
}

/// The rooms in which wired may get people further with something.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum OpenTo {
    /// None at all.
    #[default]
    None,
    /// These, by their numbers.
    These(BTreeSet<i32>),
    /// All.
    All,
}

impl OpenTo {
    /// The rooms that are named in a text, where `*` is all of them.
    #[must_use]
    pub fn named(rooms: &str) -> Self {
        let is_between = |character: char| {
            matches!(
                character,
                ',' | ';' | ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'
            )
        };
        let mut these = BTreeSet::new();
        for room in rooms.split(is_between) {
            if room == "*" {
                return Self::All;
            }
            // Only the number as it is written by itself names a room.
            let number = room.parse().ok().filter(|number: &i32| *number > 0);
            these.extend(number.filter(|number| number.to_string() == room));
        }
        if these.is_empty() {
            Self::None
        } else {
            Self::These(these)
        }
    }

    fn has(&self, room: i32) -> bool {
        match self {
            Self::None => false,
            Self::These(rooms) => rooms.contains(&room),
            Self::All => true,
        }
    }
}

/// A quest.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Assignment {
    /// Its number.
    pub id: i32,
    /// The campaign it is in, and what it is called there.
    pub campaign: String,
    /// What it is called there.
    pub code: String,
    /// The row of quests it is in, which need not be a campaign.
    pub chain: String,
    /// The lower, the sooner it comes.
    pub order: i32,
    /// Whether it is one of the day, and in no campaign.
    pub is_daily: bool,
    /// How many times something has to be done for it.
    pub needed: i32,
    /// From when it can be taken, in seconds since 1970, or 0.
    pub starts_at: i64,
    /// From when it no longer can, or 0.
    pub ends_at: i64,
    /// Where wired may get people further with it.
    pub open_to: OpenTo,
}

impl Assignment {
    const fn has_ended(&self, now: i64) -> bool {
        self.ends_at > 0 && now >= self.ends_at
    }

    const fn is_open(&self, now: i64) -> bool {
        now >= self.starts_at && !self.has_ended(now)
    }
}

/// A task of the day.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Exercise {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub code: String,
    /// How many times it has to be done.
    pub needed: i32,
    /// Where wired may get people further with it.
    pub open_to: OpenTo,
}

/// All quests and tasks there are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Syllabus {
    quests: Vec<Assignment>,
    tasks: Vec<Exercise>,
}

/// How far somebody is with a quest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuestHeadway {
    /// How many times they have done it.
    pub progress: i32,
    /// Whether they are on it.
    pub is_accepted: bool,
    /// When they last took it, in seconds since 1970, or 0.
    pub accepted_at: i64,
    /// When they completed it, or 0.
    pub completed_at: i64,
}

impl QuestHeadway {
    const fn is_completed(self) -> bool {
        self.completed_at > 0
    }
}

/// How far somebody is with a task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskHeadway {
    /// How many times they have done it.
    pub repeats: i32,
    /// Whether there is still something to do.
    pub is_open: bool,
}

impl Default for TaskHeadway {
    fn default() -> Self {
        Self {
            repeats: 0,
            is_open: true,
        }
    }
}

/// How far somebody is with all of it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Headway {
    /// With each quest they ever took, by the numbers of those.
    pub quests: BTreeMap<i32, QuestHeadway>,
    /// The day the tasks are of, counted from 1970.
    pub day: i64,
    /// With the tasks of that day.
    pub tasks: BTreeMap<i32, TaskHeadway>,
}

/// Something a box has had become of how far somebody is, for the hotel to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PursuitDeed {
    /// About a quest.
    Quest {
        /// Which.
        quest: i32,
        /// Whether they go on it first.
        is_taken: bool,
        /// How many times they have done it then, if that is said.
        progress: Option<i32>,
    },
    /// They have done a task so many times today.
    Task {
        /// Which.
        task: i32,
        /// How many times.
        repeats: i32,
    },
}

/// What comes of getting somebody further: what the hotel is to do, and whether they have got anywhere.
type Upshot = (Option<PursuitDeed>, bool);

const NOTHING: Upshot = (None, false);

/// Where and when somebody gets further.
#[derive(Debug, Clone, Copy)]
pub(super) struct Setting {
    pub(super) room: i32,
    pub(super) now: i64,
}

impl Syllabus {
    /// One with these.
    #[must_use]
    pub fn new(
        quests: impl IntoIterator<Item = Assignment>,
        tasks: impl IntoIterator<Item = Exercise>,
    ) -> Self {
        let mut quests: Vec<_> = quests.into_iter().collect();
        quests.sort_by_key(|quest| (quest.order, quest.id));
        Self {
            quests,
            tasks: tasks.into_iter().collect(),
        }
    }

    /// The quest that goes by this: its campaign and what it is called there, or only the latter if no other is.
    fn quest(&self, code: &str) -> Option<&Assignment> {
        let is_it = |quest: &&Assignment| {
            let rest = code.strip_prefix(quest.campaign.as_str());
            rest.and_then(|rest| rest.strip_prefix('.')) == Some(quest.code.as_str())
        };
        self.quests.iter().find(is_it).or_else(|| {
            let mut alike = self.quests.iter().filter(|quest| quest.code == code);
            alike.next().filter(|_| alike.next().is_none())
        })
    }

    /// The quests of a row, one after the other, or else of a campaign.
    fn chain(&self, code: &str) -> Vec<&Assignment> {
        let of = |is_one: &dyn Fn(&Assignment) -> bool| {
            let quests = self.quests.iter().filter(|quest| !quest.is_daily);
            quests.filter(|quest| is_one(quest)).collect::<Vec<_>>()
        };
        let steps = of(&|quest| quest.chain == code);
        if steps.is_empty() {
            of(&|quest| quest.campaign == code)
        } else {
            steps
        }
    }

    /// The task that goes by this, or by its number if none is called that.
    fn task(&self, code: &str) -> Option<&Exercise> {
        let mut alike = self.tasks.iter().filter(|task| task.code == code);
        match (alike.next(), alike.next()) {
            (Some(task), None) => Some(task),
            (Some(_), Some(_)) => None,
            (None, _) => {
                let is_number = code.len() <= 9 && code.bytes().all(|byte| byte.is_ascii_digit());
                let id: i32 = code.parse().ok().filter(|_| is_number)?;
                self.tasks.iter().find(|task| task.id == id)
            }
        }
    }

    /// What the variable of a box is for somebody who is this far, if they have it. Everybody has that of a task.
    pub(super) fn held(&self, what: &Pursuit, how: &Headway, now: i64) -> Option<Held> {
        let (number, since, changed) = match what.of {
            Aim::Quest => {
                let quest = self.quest(&what.code)?;
                let how = how.quests.get(&quest.id)?;
                let number = if how.is_completed() {
                    quest.needed
                } else {
                    how.progress.clamp(0, quest.needed.max(0))
                };
                (
                    number,
                    how.accepted_at,
                    how.accepted_at.max(how.completed_at),
                )
            }
            Aim::Chain => {
                let steps = self.chain(&what.code);
                let steps = steps.iter().filter_map(|quest| how.quests.get(&quest.id));
                let steps: Vec<&QuestHeadway> = steps.collect();
                let done = steps.iter().filter(|how| how.is_completed()).count();
                let since = steps.iter().map(|how| how.accepted_at).filter(|&at| at > 0);
                let changed = steps
                    .iter()
                    .map(|how| how.accepted_at.max(how.completed_at));
                (
                    i32::try_from(done).unwrap_or(i32::MAX),
                    since.min().unwrap_or_default(),
                    changed.max()?,
                )
            }
            Aim::Task => {
                let task = self.task(&what.code)?;
                let today = day(now);
                let how = Some(how).filter(|how| how.day == today);
                let how = how.and_then(|how| how.tasks.get(&task.id));
                let how = how.copied().unwrap_or_default();
                let number = if how.is_open {
                    how.repeats.min(task.needed)
                } else {
                    task.needed
                };
                let began = today.saturating_mul(SECONDS_IN_A_DAY);
                (number, began, began)
            }
        };
        Some(Held {
            number: Some(number),
            since: seconds(since.max(0)),
            changed: seconds(changed.max(0)),
        })
    }

    /// Gives somebody the variable of a box: they go on the quest, or on the next of a row. If they have it already it is
    /// only set, and only if it is to be given anew.
    pub(super) fn give(
        &self,
        what: &Pursuit,
        how: &mut Headway,
        number: Option<i32>,
        replaces: bool,
        at: Setting,
    ) -> Upshot {
        let is_had = self.held(what, how, at.now).is_some();
        if is_had && !replaces {
            return NOTHING;
        }
        let quest = match what.of {
            Aim::Quest if !is_had => self.quest(&what.code),
            Aim::Chain => {
                let is_next = |quest: &&&Assignment| {
                    let how = how.quests.get(&quest.id);
                    how.is_none_or(|how| !how.is_completed())
                };
                let steps = self.chain(&what.code);
                let next = steps.iter().find(is_next).copied();
                let is_on_it = |quest: &&Assignment| {
                    let how = how.quests.get(&quest.id);
                    how.is_some_and(|how| how.is_accepted)
                };
                next.filter(|quest| !is_on_it(quest))
            }
            Aim::Quest | Aim::Task => {
                return number.map_or(NOTHING, |number| self.set(what, how, number, at));
            }
        };
        let quest = quest.filter(|quest| quest.open_to.has(at.room));
        let Some(quest) = quest.filter(|quest| self.take(quest, how, at.now)) else {
            return NOTHING;
        };
        let progress = number.filter(|&number| number > 0 && what.of == Aim::Quest);
        if let Some(progress) = progress {
            self.come_to(quest, how, progress, at.now);
        }
        let deed = PursuitDeed::Quest {
            quest: quest.id,
            is_taken: true,
            progress,
        };
        (Some(deed), true)
    }

    /// Sets what the variable of a box is for somebody who has it. How many of a row are completed cannot be.
    pub(super) fn set(
        &self,
        what: &Pursuit,
        how: &mut Headway,
        number: i32,
        at: Setting,
    ) -> Upshot {
        match what.of {
            Aim::Quest => {
                let quest = self.quest(&what.code);
                let quest = quest.filter(|quest| quest.open_to.has(at.room));
                let is_on_it = quest.and_then(|quest| {
                    let how = how.quests.get(&quest.id)?;
                    let is_open = quest.is_daily || !how.is_completed();
                    is_open.then_some(how.is_accepted && !how.is_completed())
                });
                let Some((quest, is_on_it)) = quest.zip(is_on_it) else {
                    return NOTHING;
                };
                if !is_on_it && !self.take(quest, how, at.now) {
                    return NOTHING;
                }
                let is_done = self.come_to(quest, how, number, at.now);
                let deed = PursuitDeed::Quest {
                    quest: quest.id,
                    is_taken: !is_on_it,
                    progress: Some(number),
                };
                ((is_done || !is_on_it).then_some(deed), is_done)
            }
            Aim::Chain => NOTHING,
            Aim::Task => {
                let task = self.task(&what.code);
                let Some(task) = task.filter(|task| task.open_to.has(at.room)) else {
                    return NOTHING;
                };
                let today = day(at.now);
                if how.day != today {
                    (how.day, how.tasks) = (today, BTreeMap::new());
                }
                let repeats = number.clamp(0, task.needed.max(0));
                let how = how.tasks.entry(task.id).or_default();
                if !how.is_open || how.repeats == repeats {
                    return NOTHING;
                }
                how.repeats = repeats;
                how.is_open = repeats < task.needed;
                let deed = PursuitDeed::Task {
                    task: task.id,
                    repeats,
                };
                (Some(deed), true)
            }
        }
    }

    /// Whether somebody can go on a quest: on one of the day once a day, and on that of a campaign that comes next.
    fn can_take(&self, quest: &Assignment, how: &Headway, now: i64) -> bool {
        let headway = |quest: &Assignment| how.quests.get(&quest.id).copied().unwrap_or_default();
        if quest.is_daily {
            let completed_at = headway(quest).completed_at;
            let is_done = completed_at > 0 && day(completed_at) >= day(now);
            return quest.is_open(now) && !is_done;
        }
        let mut campaign = self.quests.iter();
        let next = campaign.find(|other| {
            let is_of_it = !other.is_daily && other.campaign == quest.campaign;
            is_of_it && !headway(other).is_completed() && !other.has_ended(now)
        });
        next.is_some_and(|next| next.id == quest.id && next.is_open(now))
    }

    /// Somebody goes on a quest, and is on no other then. Says whether they can.
    fn take(&self, quest: &Assignment, how: &mut Headway, now: i64) -> bool {
        if !self.can_take(quest, how, now) {
            return false;
        }
        for (&other, how) in &mut how.quests {
            how.is_accepted &= other == quest.id;
        }
        let how = how.quests.entry(quest.id).or_default();
        if how.is_completed() {
            *how = QuestHeadway::default();
        }
        how.is_accepted = true;
        how.accepted_at = now;
        true
    }

    /// Somebody who is on a quest has done it so many times, and has completed it if that is enough. Says whether it is
    /// anything new.
    fn come_to(&self, quest: &Assignment, how: &mut Headway, progress: i32, now: i64) -> bool {
        // Whoever is on one whose time is over is on none any more.
        for (id, how) in &mut how.quests {
            let on = self.quests.iter().find(|quest| quest.id == *id);
            how.is_accepted &= !on.is_some_and(|on| on.has_ended(now));
        }
        let Some(how) = how.quests.get_mut(&quest.id) else {
            return false;
        };
        let progress = progress.clamp(0, quest.needed.max(0));
        if !how.is_accepted || how.is_completed() || how.progress == progress {
            return false;
        }
        how.progress = progress;
        if progress >= quest.needed {
            how.is_accepted = false;
            how.completed_at = now;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{Assignment, Exercise, Headway, OpenTo, PursuitDeed, Setting, Syllabus};
    use crate::furniture::wired::{Aim, Pursuit};

    const HERE: Setting = Setting {
        room: 7,
        now: 86_400 * 20_000 + 50,
    };

    fn quest(id: i32, code: &str) -> Assignment {
        Assignment {
            id,
            campaign: "chat".to_owned(),
            code: code.to_owned(),
            chain: "row".to_owned(),
            order: id,
            needed: 5,
            open_to: OpenTo::named("7"),
            ..Assignment::default()
        }
    }

    fn syllabus() -> Syllabus {
        let task = Exercise {
            id: 4,
            code: "dance".to_owned(),
            needed: 3,
            open_to: OpenTo::All,
        };
        Syllabus::new([quest(2, "second"), quest(1, "first")], [task])
    }

    fn about(of: Aim, code: &str) -> Pursuit {
        Pursuit::new(of, "name", code, 0)
    }

    fn number(syllabus: &Syllabus, what: &Pursuit, how: &Headway) -> Option<i32> {
        syllabus
            .held(what, how, HERE.now)
            .and_then(|held| held.number)
    }

    #[test]
    fn rooms_are_named_by_their_numbers() {
        assert_eq!(OpenTo::named(""), OpenTo::None);
        assert_eq!(OpenTo::named("07;x"), OpenTo::None);
        assert_eq!(OpenTo::named("7, 9;*"), OpenTo::All);
        let these = OpenTo::named("7\t9");
        assert!(these.has(9) && !these.has(8));
    }

    #[test]
    fn a_quest_is_found_by_its_campaign_or_by_a_name_no_other_has() {
        let mut other = quest(3, "first");
        other.campaign = "walk".to_owned();
        let syllabus = Syllabus::new([quest(1, "first"), quest(2, "second"), other], []);
        let id = |code| syllabus.quest(code).map(|quest| quest.id);
        assert_eq!(id("walk.first"), Some(3));
        assert_eq!(id("second"), Some(2));
        assert_eq!(id("first"), None);
        assert_eq!(id("chat.third"), None);
    }

    #[test]
    fn a_row_goes_on_with_what_is_not_completed() {
        let syllabus = syllabus();
        let (row, first) = (about(Aim::Chain, "row"), about(Aim::Quest, "first"));
        let mut how = Headway::default();
        assert_eq!(number(&syllabus, &row, &how), None);
        let (deed, _) = syllabus.give(&row, &mut how, Some(9), false, HERE);
        let taken = PursuitDeed::Quest {
            quest: 1,
            is_taken: true,
            progress: None,
        };
        assert_eq!(deed, Some(taken));
        assert_eq!(number(&syllabus, &row, &how), Some(0));
        assert_eq!(
            syllabus.give(&row, &mut how, None, true, HERE),
            (None, false)
        );
        assert_eq!(syllabus.set(&row, &mut how, 1, HERE), (None, false));

        assert!(syllabus.set(&first, &mut how, 99, HERE).1);
        assert_eq!(number(&syllabus, &first, &how), Some(5));
        assert_eq!(number(&syllabus, &row, &how), Some(1));
        assert!(
            !syllabus.set(&first, &mut how, 2, HERE).1,
            "it is completed"
        );
        let (deed, _) = syllabus.give(&row, &mut how, None, true, HERE);
        assert!(matches!(deed, Some(PursuitDeed::Quest { quest: 2, .. })));
    }

    #[test]
    fn a_quest_is_taken_again_before_it_is_gone_on_with() {
        let syllabus = syllabus();
        let first = about(Aim::Quest, "chat.first");
        let mut how = Headway::default();
        assert_eq!(syllabus.set(&first, &mut how, 2, HERE), (None, false));
        assert!(syllabus.give(&first, &mut how, Some(2), false, HERE).1);
        assert_eq!(number(&syllabus, &first, &how), Some(2));
        if let Some(how) = how.quests.get_mut(&1) {
            how.is_accepted = false;
        }
        let (deed, is_done) = syllabus.set(&first, &mut how, 2, HERE);
        assert!(deed.is_some() && !is_done, "they are on it, and no further");
        let elsewhere = Setting { room: 8, ..HERE };
        assert_eq!(syllabus.set(&first, &mut how, 3, elsewhere), (None, false));
    }

    #[test]
    fn a_task_is_everybodys_and_begins_anew_every_day() {
        let syllabus = syllabus();
        let dance = about(Aim::Task, "4");
        let mut how = Headway::default();
        assert_eq!(number(&syllabus, &dance, &how), Some(0));
        assert!(syllabus.set(&dance, &mut how, 2, HERE).1);
        assert!(!syllabus.set(&dance, &mut how, 2, HERE).1);
        assert_eq!(number(&syllabus, &dance, &how), Some(2));
        let tomorrow = HERE.now + 86_400;
        let held = syllabus.held(&dance, &how, tomorrow);
        assert_eq!(held.and_then(|held| held.number), Some(0));
        assert!(syllabus.set(&dance, &mut how, 7, HERE).1);
        assert!(!syllabus.set(&dance, &mut how, 1, HERE).1, "it is done");
    }
}
