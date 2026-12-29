//! What a room is to do at some moment, to the thousandth of a second.
//!
//! Most of a room keeps to its cycles. A ball that rolls does not: it takes a step every so many thousandths of a
//! second, whenever a cycle begins. What is on the timetable is done when its moment has come, between two cycles if that
//! is when it is, and in the order of the moments.

use std::collections::BTreeMap;
use std::time::Duration;

use super::Room;
use super::games::Task;
use super::visitor::Client;

/// How long a cycle is, in thousandths of a second.
const CYCLE: u64 = 500;

/// What there is to do, and when.
#[derive(Debug, Default)]
pub(super) struct Timetable {
    /// When this cycle began, counted from when the room was opened.
    began: u64,
    /// What time it is.
    now: u64,
    /// How much later it is than that for what a cycle does before anything on the timetable is.
    ahead: u64,
    /// How much has been put on the timetable. Of two things at the same moment the first put on it is done first.
    count: u64,
    tasks: BTreeMap<(u64, u64), Task>,
}

impl Timetable {
    /// Has something be done after so many thousandths of a second.
    pub(super) fn plan(&mut self, after: u64, task: Task) {
        self.count += 1;
        let at = self.moment() + after;
        self.tasks.insert((at, self.count), task);
    }

    /// What time it is for whoever plans something. In a cycle that comes late, things are done one after the other as if
    /// it did not.
    pub(super) fn moment(&self) -> u64 {
        if self.ahead == 0 {
            self.now
        } else {
            self.now.max(self.began + self.ahead)
        }
    }

    /// How long it is from now until the second cycle after this one begins. What is done late counts from when it was due.
    pub(super) fn until_second_cycle(&self) -> u64 {
        2 * CYCLE - self.moment().rem_euclid(CYCLE)
    }

    /// Some cycles have begun, and other things come before what is on the timetable.
    pub(super) fn look_ahead(&mut self, cycles: u32) {
        self.ahead = u64::from(cycles) * CYCLE;
    }

    /// The next thing whose moment has come by then. It is that moment from now on.
    fn next_by(&mut self, limit: u64) -> Option<Task> {
        let entry = self.tasks.first_entry()?;
        let (at, _) = *entry.key();
        if at > limit {
            return None;
        }
        self.now = self.now.max(at);
        Some(entry.remove())
    }
}

impl<C: Client> Room<C> {
    /// Some cycles have begun. Whatever was to be done by now is.
    pub(super) fn keep_time(&mut self, cycles: u32) {
        self.timetable.began += u64::from(cycles) * CYCLE;
        self.timetable.ahead = 0;
        self.do_what_is_due(self.timetable.began, false);
    }

    /// It is so long after the cycle began. Whatever was to be done by now is.
    pub(super) fn catch_up_with(&mut self, into_cycle: Duration) {
        let into_cycle = u64::try_from(into_cycle.as_millis()).unwrap_or(CYCLE);
        self.do_what_is_due(self.timetable.began + into_cycle.min(CYCLE - 1), true);
    }

    fn do_what_is_due(&mut self, limit: u64, is_between: bool) {
        while let Some(task) = self.timetable.next_by(limit) {
            if is_between {
                self.wired.interrupt();
            } else {
                self.wired.begin();
            }
            self.do_task(task);
            if is_between {
                self.declare();
            }
        }
        self.timetable.now = self.timetable.now.max(limit);
    }

    /// How long after the cycle began the next thing is due, if that is before the next cycle.
    pub(super) fn due_in_cycle(&self) -> Option<Duration> {
        let (&(at, _), _) = self.timetable.tasks.first_key_value()?;
        let after = at.saturating_sub(self.timetable.began);
        (after < CYCLE).then(|| Duration::from_millis(after))
    }
}
