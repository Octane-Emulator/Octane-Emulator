//! Wired getting people further with what the whole hotel counts: achievements, reward tracks, quests and tasks of the day.
//!
//! A room says who is to get how far, and the hotel whether they may. What comes of it is what would if they had done it
//! themselves.

use std::collections::HashMap;
use std::sync::Arc;

use octane_game::{
    Advancement, Entry, Gain, Headway, PursuitDeed, Step, Syllabus, VisitId, WiredCommand,
};
use octane_net::ConnectionId;

use super::entrance::key;
use super::rooms::Visit;
use super::{Hotel, Moment};
use crate::account::Account;
use crate::quest::Quests;
use crate::task::Tasks;
use crate::track::{Task, Track, packet};
use crate::wired::progress::{Ration, Rations};

/// What wired can get people further with, and has lately.
#[derive(Debug)]
pub(super) struct Gains {
    /// What rooms have to know of the quests and the tasks of the day there are.
    pub(super) syllabus: Arc<Syllabus>,
    rations: Rations,
    /// How far somebody is to be with an achievement, as long as the database has not said so.
    expected: HashMap<(i32, String), i32>,
}

impl Gains {
    pub(super) fn of(quests: &Quests, tasks: &Tasks) -> Self {
        let syllabus = Syllabus::new(quests.assignments(), tasks.exercises());
        Self {
            syllabus: Arc::new(syllabus),
            rations: Rations::default(),
            expected: HashMap::new(),
        }
    }

    /// The quests or the tasks are others from now on.
    fn learn(&mut self, quests: &Quests, tasks: &Tasks) {
        self.syllabus = Arc::new(Syllabus::new(quests.assignments(), tasks.exercises()));
    }

    /// The database is done with something somebody has achieved, and has them be this far if it came to anything. Of what it
    /// has not got to yet something is still expected.
    pub(super) fn settle(&mut self, user: i32, name: &str, progress: Option<i32>) {
        if self.expected.is_empty() {
            return;
        }
        let key = (user, name.to_owned());
        let expected = self.expected.get(&key).copied();
        let is_on_its_way = |expected| progress.is_some_and(|progress| progress < expected);
        if !expected.is_some_and(is_on_its_way) {
            self.expected.remove(&key);
        }
    }
}

/// How far somebody is with all of them.
pub(super) fn headway(account: &Account, now: Moment) -> Headway {
    let quests = account.quests.0.iter();
    Headway {
        quests: quests.map(|(&quest, how)| (quest, how.headway())).collect(),
        ..account.efforts.headway(now.seconds())
    }
}

impl Hotel {
    /// Tells the open rooms what wired can get people further with, as that is no longer what it was.
    pub(super) fn teach_wired(&mut self) {
        self.gains.learn(&self.quests, &self.tasks);
        for &room in self.open.keys() {
            let achievements = Arc::clone(&self.house.wired.achievements.allowed);
            let syllabus = Arc::clone(&self.gains.syllabus);
            self.tell_room(room, WiredCommand::Learn(achievements, syllabus).into());
        }
    }

    /// A box has something done that is for the hotel to do.
    pub(super) fn asked_by_wired(&mut self, room: i32, entry: Entry, now: Moment) {
        match entry {
            Entry::Advanced(advancement) => self.advanced(room, *advancement, now),
            Entry::Pursued(visit, deed) => self.pursued(visit, deed, now),
            Entry::Enrolled(owner, who, enrolling) => {
                self.enrolled(room, owner, &who, enrolling);
            }
            Entry::GuildsAsked(visit, item, owner, form) => {
                self.list_guilds_for_box(room, (visit, item, form), owner);
            }
            Entry::Wished(visit, link, wish, standing) => {
                self.link_wished(room, visit, link, wish, standing);
            }
            Entry::Withdrawn(visit, withdrawal) => {
                self.withdrawn(room, visit, withdrawal, now);
            }
            Entry::DrawnUp(visit, count, blueprint) => self.drawn_up(visit, count, blueprint),
            Entry::MaterialAsked(visit, construction, material) => {
                self.material_asked(room, visit, construction, material, now);
            }
            Entry::Built(visit, construction, appraisal) => {
                self.boxes_built(visit, construction, appraisal);
            }
            _ => {}
        }
    }

    /// Wired gets people further, as far as they are still in the room it is in.
    fn advanced(&mut self, room: i32, advancement: Advancement, now: Moment) {
        let Advancement { who, what } = advancement;
        let who = who.into_iter().filter_map(|visit| self.visits.get(&visit));
        let who = who.filter(|visit| visit.room == room);
        let who: Vec<i32> = who.map(|visit| visit.user).collect();
        match what {
            Gain::Step(name) => {
                for user in who {
                    self.achieve(user, &name, Step::By(1));
                }
            }
            Gain::Achievement {
                name,
                amount,
                is_raised,
            } => {
                for user in who {
                    self.advance(user, &name, (amount, is_raised), now);
                }
            }
            Gain::Task {
                track,
                task,
                times,
                is_added,
            } => {
                if !self.house.wired.tracks.allows_task(&track, &task) {
                    return;
                }
                let Some(track) = self.running_track(&track, now) else {
                    return;
                };
                let Some(task) = track.tasks.iter().find(|known| known.id == task) else {
                    return;
                };
                for user in who {
                    self.advance_on_track(user, (&track, task), (times, is_added), now);
                }
            }
            Gain::Reset(track) => {
                if let Some(track) = self.running_track(&track, now) {
                    self.reset_track(&who, &track);
                }
            }
        }
    }

    /// Gets somebody so much further with an achievement, or as far, as much of that as they can still have for now.
    fn advance(&mut self, user: i32, name: &str, (amount, is_raised): (i32, bool), now: Moment) {
        let policy = &self.house.wired.achievements;
        let achievement = self.achievements.named(name);
        let Some(achievement) = achievement.filter(|_| policy.allows(name)) else {
            return;
        };
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let known = self
            .guest(id)
            .map(|guest| guest.account.progress.with(name));
        let key = (user, name.to_owned());
        let expected = self.gains.expected.get(&key).copied();
        let before = known.unwrap_or_default().max(0);
        let before = expected.map_or(before, |expected| expected.max(before));
        // What there is nothing more of does not use up what they can still have.
        if !achievement.is_open() || achievement.is_done(before) {
            return;
        }
        let wanted = if is_raised {
            amount.saturating_sub(before)
        } else {
            amount
        };
        let ration = Ration::Achievement(key.1.clone());
        let given = self
            .gains
            .rations
            .take(user, &ration, wanted, policy, now.instant);
        if given > 0 {
            let after = before.saturating_add(given);
            self.gains.expected.insert(key, after);
            // Up to so much, whatever else they have done by then.
            let step = if is_raised {
                Step::UpTo(after)
            } else {
                Step::By(given)
            };
            self.achieve(user, name, step);
        }
    }

    /// A track people can do something for just now. The days after it is over do not count.
    fn running_track(&self, name: &str, now: Moment) -> Option<Arc<Track>> {
        let mut running = self.tracks.running(now.seconds());
        running.find(|track| track.id == name).cloned()
    }

    /// Has somebody have done a task of a track so many times more, or so many times, which can be less than they had. What is
    /// more they only get as much of as they can still have.
    fn advance_on_track(
        &mut self,
        user: i32,
        (track, task): (&Track, &Task),
        (times, is_added): (i32, bool),
        now: Moment,
    ) {
        let Some(&id) = self.connections.get(&user) else {
            return;
        };
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let journey = guest.account.journeys.on_mut(&track.id);
        if task.is_premium && !journey.has_paid {
            return;
        }
        let before = journey.of(&task.id).now;
        let wanted = if is_added {
            times
        } else {
            times.saturating_sub(before)
        };
        let change = if wanted > 0 {
            let ration = Ration::Track(track.id.clone());
            let policy = &self.house.wired.tracks;
            let rations = &mut self.gains.rations;
            let given = rations.take(user, &ration, wanted, policy, now.instant);
            if given == 0 {
                return;
            }
            given
        } else {
            wanted
        };
        self.set_on_track(id, (track, task), before.saturating_add(change));
    }

    /// Has people have done nothing of a track, as far as wired may do something with its tasks. Their points and what they
    /// have taken stays theirs.
    fn reset_track(&mut self, who: &[i32], track: &Track) {
        let policy = &self.house.wired.tracks;
        let tasks = track.tasks.iter();
        let tasks: Vec<&Task> = tasks
            .filter(|task| policy.allows_task(&track.id, &task.id))
            .collect();
        for user in who {
            if let Some(&id) = self.connections.get(user) {
                for task in &tasks {
                    self.set_on_track(id, (track, task), 0);
                }
            }
        }
    }

    fn set_on_track(&mut self, id: ConnectionId, (track, task): (&Track, &Task), times: i32) {
        let Some(guest) = self.guest_mut(id) else {
            return;
        };
        let user = guest.account.id;
        let journey = guest.account.journeys.on_mut(&track.id);
        let before = journey.points;
        let Some((times, points)) = journey.come_to(track, task, times) else {
            return;
        };
        if points != before {
            self.keep_points(id, &track.id);
        }
        self.tell(id, packet::moved(&track.id, &task.id, times.now, points));
        let (track, task) = (track.id.clone(), task.id.clone());
        self.desk
            .note(key(user), "how far somebody is on a track", move |store| {
                store.keep_times(user, (&track, &task), times)
            });
    }

    /// A box has had become something of how far somebody is with a quest or a task. The hotel does it if that can be, and
    /// says how far they are then in either case: the room goes by what it expects until it hears of that.
    fn pursued(&mut self, visit: VisitId, deed: PursuitDeed, now: Moment) {
        let user = self.visits.get(&visit).map(|&Visit { user, .. }| user);
        let id = user.and_then(|user| self.connections.get(&user).copied());
        let Some(id) = id else {
            return;
        };
        match deed {
            PursuitDeed::Quest {
                quest,
                is_taken,
                progress,
            } => {
                let is_on_it = !is_taken || self.take_quest(id, quest, now);
                if let Some(progress) = progress.filter(|_| is_on_it) {
                    self.set_quest(id, quest, progress, now);
                }
            }
            PursuitDeed::Task { task, repeats } => {
                if let Some(task) = self.tasks.get(task).cloned() {
                    let repeats = repeats.clamp(0, task.needed);
                    let as_often = |before| (before != repeats).then_some(repeats);
                    self.do_task_times(id, &task, as_often, now);
                }
            }
        }
        self.tell_headway(id, Some(visit), now);
    }

    /// Tells the room somebody is in how far they are with quests and tasks, be it because of what a box has had done during
    /// a visit or not. If that was an earlier one, then it is no answer to anything the room they are in now has asked for.
    pub(super) fn tell_headway(&self, id: ConnectionId, asked: Option<VisitId>, now: Moment) {
        let Some(guest) = self.guest(id) else {
            return;
        };
        if let Some(stay) = guest.stay() {
            let headway = Box::new(headway(&guest.account, now));
            let is_answer = asked == Some(stay.visit);
            let command = WiredCommand::Headway(stay.visit, headway, is_answer);
            self.tell_room(stay.room, command.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Gains, Quests, Tasks};

    #[test]
    fn what_the_database_has_not_got_to_is_still_expected() {
        let mut gains = Gains::of(&Quests::default(), &Tasks::default());
        let key = (7, "Tag".to_owned());
        gains.expected.insert(key.clone(), 8);
        gains.settle(7, "Tag", Some(5));
        assert_eq!(gains.expected.get(&key), Some(&8));
        gains.settle(7, "Tag", Some(8));
        assert_eq!(gains.expected.get(&key), None);
        gains.expected.insert(key.clone(), 8);
        gains.settle(7, "Tag", None);
        assert_eq!(gains.expected.get(&key), None);
    }
}
