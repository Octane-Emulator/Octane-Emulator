//! Whom conditions have let by that do so once, once a day or once in a while.
//!
//! A box only counts somebody as let by when its stack goes off with something to do. The room keeps who has been, and has
//! that written down with the box every few seconds, and when it closes.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;

use super::event::Who;
use super::stack::Scene;
use super::{Wired, clock};
use crate::furniture::ItemId;
use crate::furniture::wired::{Once, Setup};
use crate::room::Room;
use crate::room::clock::{Countdown, seconds};
use crate::room::ledger::Entry;
use crate::room::visitor::Client;

/// How many people a box remembers. After that the first are let by once more.
const MOST: usize = 10_000;

/// How many seconds go by at most until it is written down who has been let by.
const WRITE_DOWN_EVERY: u32 = 10;

/// How many seconds there are in a day.
const DAY: i64 = 24 * 60 * 60;

/// Whom a box has let by, and when.
#[derive(Debug, Default)]
pub(super) struct Passes {
    /// The last time of each, by their number, and how many had been let by before that. A time is a pulse where the box
    /// counts seconds, and the day where it counts days.
    by: BTreeMap<i32, (u64, i64)>,
    /// The same people in the order they have been.
    order: BTreeMap<u64, i32>,
    next: u64,
}

/// The boxes that have let somebody by since that was written down.
#[derive(Debug, Default)]
pub(super) struct Passed {
    boxes: BTreeSet<ItemId>,
    due: Countdown,
}

impl Passes {
    /// The box is set, or comes out of the database with those it has let by. One that counts seconds begins anew whenever
    /// somebody sets it, and the others go on.
    pub(super) fn begin(&mut self, setup: &Setup, passed: Option<Once>) {
        match passed {
            Some(Once::First(users)) => users.into_iter().for_each(|user| self.note(user, 0)),
            Some(Once::Daily(days)) => {
                for (user, day) in days {
                    self.note(user, day.into());
                }
            }
            Some(Once::Rested(_)) | None => {}
        }
        if !matches!(setup.once(), Some(Once::First(_) | Once::Daily(_))) {
            *self = Self::default();
        }
    }

    fn last(&self, user: i32) -> Option<i64> {
        self.by.get(&user).map(|&(_, at)| at)
    }

    /// Somebody has been let by. They are the last who has.
    fn note(&mut self, user: i32, at: i64) {
        if let Some((order, _)) = self.by.insert(user, (self.next, at)) {
            self.order.remove(&order);
        }
        self.order.insert(self.next, user);
        self.next += 1;
        while self.order.len() > MOST
            && let Some((_, first)) = self.order.pop_first()
        {
            self.by.remove(&first);
        }
    }

    /// Everybody who has been, in that order, with when they were.
    fn all(&self) -> impl Iterator<Item = (i32, i64)> {
        let users = self.order.values().copied();
        users.filter_map(|user| Some((user, self.last(user)?)))
    }
}

impl Passed {
    /// A box is gone.
    pub(super) fn forget(&mut self, id: ItemId) {
        self.boxes.remove(&id);
    }
}

impl Wired {
    /// What a box is set to together with those it has let by, as it is written down.
    pub(super) fn with_passed(&self, id: ItemId, setup: Setup) -> Setup {
        let Some(passes) = self.boxes.get(&id).map(|placed| &placed.memory.passes) else {
            return setup;
        };
        let once = match setup.once() {
            Some(Once::First(_)) => Once::First(passes.all().map(|(user, _)| user).collect()),
            Some(Once::Daily(_)) => {
                let day = |day: i64| i32::try_from(day).unwrap_or_default();
                Once::Daily(passes.all().map(|(user, at)| (user, day(at))).collect())
            }
            Some(Once::Rested(_)) | None => return setup,
        };
        setup.passed(once)
    }
}

impl<C: Client> Room<C> {
    /// Whether a box lets by whoever set the trigger off. Nobody else is ever let by, and no bot or pet.
    pub(super) fn lets_by(&self, once: &Once, id: ItemId, scene: &Scene) -> bool {
        let Some(user) = self.user_who(scene) else {
            return false;
        };
        let placed = self.wired.boxes.get(&id);
        let last = placed.and_then(|placed| placed.memory.passes.last(user));
        let Some(last) = last else {
            return true;
        };
        match once {
            Once::Rested(time) => {
                let rest = clock::pulses(time.saturating_mul(1_000));
                self.pulse() >= last.saturating_add(i64::try_from(rest).unwrap_or(i64::MAX))
            }
            Once::First(_) => false,
            // It may be the day before again, if the room goes by other clocks now.
            Once::Daily(_) => last != self.today(),
        }
    }

    /// A stack goes off for whoever set the trigger off, and these are its conditions that are met. Those that let everybody
    /// by only so often have let them by.
    pub(super) fn let_by(&mut self, met: &[ItemId], scene: &Scene) {
        let Some(user) = self.user_who(scene) else {
            return;
        };
        let (pulse, today) = (self.pulse(), self.today());
        for &id in met {
            let Some(placed) = self.wired.boxes.get_mut(&id) else {
                continue;
            };
            let at = match placed.setup.once() {
                Some(Once::Rested(_)) => pulse,
                Some(Once::First(_)) => 0,
                Some(Once::Daily(_)) => today,
                None => continue,
            };
            placed.memory.passes.note(user, at);
            if !matches!(placed.setup.once(), Some(Once::Rested(_))) {
                self.wired.passed.boxes.insert(id);
            }
        }
    }

    /// The number of whoever set the trigger off, if it is one of the people in the room.
    fn user_who(&self, scene: &Scene) -> Option<i32> {
        match scene.event.who? {
            Who::Visitor(visit) => self.visitor(visit).map(|visitor| visitor.profile.id),
            Who::Bot(_) | Who::Pet(_) => None,
        }
    }

    fn pulse(&self) -> i64 {
        i64::try_from(self.wired.now()).unwrap_or(i64::MAX)
    }

    /// Which day it is where the room is, counted since 1970.
    fn today(&self) -> i64 {
        let now = Timestamp::from_millisecond(self.wired.time()).unwrap_or_default();
        let ahead = self.settings.wired.zone.to_offset(now).seconds();
        (now.as_second() + i64::from(ahead)).div_euclid(DAY)
    }

    /// Lets some cycles go by until it is written down who has been let by.
    pub(in crate::room) fn run_passes(&mut self, cycles: u32) {
        if self.wired.passed.due.pass(cycles) && !self.wired.passed.boxes.is_empty() {
            self.wired.passed.due = Countdown::of(seconds(WRITE_DOWN_EVERY));
            self.write_down_passes();
        }
    }
}

impl<C> Room<C> {
    /// Writes down whom boxes have let by, as far as that is not known yet.
    pub(in crate::room) fn write_down_passes(&mut self) {
        for id in std::mem::take(&mut self.wired.passed.boxes) {
            if let Some(setup) = self.wired.setup(id) {
                let setup = self.wired.with_passed(id, Setup::clone(setup));
                self.ledger.enter(Entry::Wired(id, Box::new(setup)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{MOST, Passes};

    #[test]
    fn whoever_is_let_by_again_is_the_last_who_was() {
        let mut passes = Passes::default();
        for (user, at) in [(1, 5), (2, 6), (1, 7)] {
            passes.note(user, at);
        }
        assert_eq!(passes.all().collect::<Vec<_>>(), [(2, 6), (1, 7)]);
    }

    #[test]
    fn the_first_are_forgotten_once_there_are_too_many() {
        let mut passes = Passes::default();
        (0..12_000).for_each(|user| passes.note(user, 0));
        assert_eq!(passes.all().count(), MOST);
        assert_eq!((passes.last(1_999), passes.last(2_000)), (None, Some(0)));
    }
}
