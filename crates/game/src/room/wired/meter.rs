//! How much wired may do, so that no stack can keep a room, and with it the others, from running.

use std::collections::{BTreeMap, VecDeque};

use super::event::Cause;
use crate::room::visitor::VisitId;

/// How many cycles are counted together: a second.
const SECOND: u64 = 2;

/// The same in pulses.
const SECOND_IN_PULSES: u64 = 20;

/// How many things of one sort one person may set wired off with in a second.
const BY_ONE_PERSON: u32 = 5;

/// How many things of one sort may set it off in a second, whoever does them.
const OF_ONE_SORT: u32 = 1_000;

/// How many things that wired itself does may, in a second.
const BY_WIRED: u32 = 1_000;

/// How many times it may be set off by time in a second.
const BY_TIME: u32 = 200;

/// How much work it may do in a second.
const WORK: u32 = 10_000;

/// How much work it is to call a stack.
pub(super) const CALL: u32 = 10;

/// How many stacks may go off because of one that did.
const STACKS_IN_A_CHAIN: u32 = 500;

/// How much furniture and how many people they may be about, all together.
const TARGETS_IN_A_CHAIN: u32 = 25_000;

/// Counts what wired does in a second.
#[derive(Debug, Default)]
pub(super) struct Meter {
    /// The cycle the second began in.
    since: u64,
    /// What people have done, by the pulse that the second of each began in.
    by_person: BTreeMap<(VisitId, Cause), (u64, u32)>,
    by_sort: BTreeMap<Cause, u32>,
    by_wired: u32,
    by_time: u32,
    work: u32,
}

impl Meter {
    /// Comes to a cycle. What was counted is forgotten once a second is over.
    pub(super) fn come_to(&mut self, cycle: u64) {
        if cycle >= self.since + SECOND {
            *self = Self {
                since: cycle,
                by_person: std::mem::take(&mut self.by_person),
                ..Self::default()
            };
        }
    }

    /// Whether somebody may set wired off with something of this sort in a pulse. A second begins for them when they
    /// do so.
    pub(super) fn admits_person(&mut self, (visit, cause): (VisitId, Cause), now: u64) -> bool {
        self.by_person
            .retain(|_, (since, _)| now < *since + SECOND_IN_PULSES);
        let (_, so_far) = self.by_person.entry((visit, cause)).or_insert((now, 0));
        count(so_far, 1, BY_ONE_PERSON)
    }

    /// Whether something of this sort may set it off.
    pub(super) fn admits(&mut self, cause: Cause, is_by_wired: bool) -> bool {
        match cause {
            Cause::Time => count(&mut self.by_time, 1, BY_TIME),
            _ if is_by_wired => count(&mut self.by_wired, 1, BY_WIRED),
            _ => count(self.by_sort.entry(cause).or_default(), 1, OF_ONE_SORT),
        }
    }

    /// Whether it may call a stack.
    pub(super) const fn admits_call(&mut self) -> bool {
        count(&mut self.by_wired, 1, BY_WIRED)
    }

    /// Whether there would be time left for so much work.
    pub(super) const fn has_time_for(&self, work: u32) -> bool {
        self.work.saturating_add(work) <= WORK
    }

    /// So much work has been done, which nobody could tell before.
    pub(super) const fn has_done(&mut self, work: u32) {
        self.work = self.work.saturating_add(work);
    }

    /// Whether there is time left for so much work.
    pub(super) const fn admits_work(&mut self, work: u32) -> bool {
        count(&mut self.work, work, WORK)
    }
}

/// Counts so many more, if that is no more than there may be.
const fn count(so_far: &mut u32, more: u32, most: u32) -> bool {
    let counted = so_far.saturating_add(more);
    let is_admitted = counted <= most;
    if is_admitted {
        *so_far = counted;
    }
    is_admitted
}

/// Counts the stacks that go off because of one that did.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Chain {
    stacks: u32,
    targets: u32,
    is_at_an_end: bool,
}

impl Chain {
    /// Whether one was too many already.
    pub(super) const fn is_at_an_end(self) -> bool {
        self.is_at_an_end
    }

    /// Whether one more may go off that is about so many. If not, no other may either.
    pub(super) fn admits(&mut self, targets: usize) -> bool {
        let targets = u32::try_from(targets).unwrap_or(u32::MAX);
        let is_admitted = count(&mut self.stacks, 1, STACKS_IN_A_CHAIN)
            && count(&mut self.targets, targets, TARGETS_IN_A_CHAIN);
        self.is_at_an_end |= !is_admitted;
        is_admitted
    }
}

/// So many messages may be shown to somebody in so many pulses: ten in five seconds, and forty in thirty.
const RATIONS: [(usize, u64); 2] = [(10, 100), (40, 600)];

/// Keeps somebody from being shown message after message.
#[derive(Debug, Clone, Default)]
pub(in crate::room) struct Ration {
    /// The pulses they were shown the last ones in.
    shown: VecDeque<u64>,
}

impl Ration {
    /// Whether they may be shown another in this pulse.
    pub(in crate::room) fn admits(&mut self, now: u64) -> bool {
        let within = |shown: &VecDeque<u64>, pulses: u64| {
            let is_recent = |&&at: &&u64| at + pulses > now;
            shown.iter().rev().take_while(is_recent).count()
        };
        let is_admitted = RATIONS
            .iter()
            .all(|&(most, pulses)| within(&self.shown, pulses) < most);
        if is_admitted {
            self.shown.push_back(now);
            let kept = RATIONS.map(|(most, _)| most).into_iter().max();
            while self.shown.len() > kept.unwrap_or_default() {
                self.shown.pop_front();
            }
        }
        is_admitted
    }
}

#[cfg(test)]
mod tests {
    use super::{Meter, Ration};
    use crate::room::visitor::VisitId;
    use crate::room::wired::event::Cause;

    #[test]
    fn one_person_sets_off_no_more_than_five_a_second() {
        let (mut meter, visit) = (Meter::default(), VisitId::new(1));
        for _ in 0..5 {
            assert!(meter.admits_person((visit, Cause::Said), 7));
        }
        assert!(!meter.admits_person((visit, Cause::Said), 7));
        assert!(meter.admits_person((visit, Cause::Clicked), 20));
        assert!(meter.admits_person((VisitId::new(2), Cause::Said), 7));

        meter.come_to(2);
        assert!(!meter.admits_person((visit, Cause::Said), 26));
        assert!(meter.admits_person((visit, Cause::Said), 27));
    }

    #[test]
    fn work_that_nobody_could_tell_before_counts_however_much_it_is() {
        let mut meter = Meter::default();
        meter.has_done(9_999);
        assert!(meter.has_time_for(1));
        meter.has_done(50_000);
        assert!(!meter.has_time_for(1));
        meter.come_to(2);
        assert!(meter.has_time_for(1));
    }

    #[test]
    fn work_that_does_not_fit_takes_nothing_from_what_does() {
        let mut meter = Meter::default();
        assert!(meter.admits_work(9_999));
        assert!(!meter.admits_work(2));
        assert!(meter.admits_work(1));
    }

    #[test]
    fn messages_are_rationed_for_a_while_and_for_longer() {
        let mut ration = Ration::default();
        let shown_in =
            |ration: &mut Ration, now: u64| (0..20).filter(|_| ration.admits(now)).count();
        let pulses = [0, 99, 100, 200, 300, 400, 599, 600];
        let shown = pulses.map(|now| shown_in(&mut ration, now));
        assert_eq!(shown, [10, 0, 10, 10, 10, 0, 0, 10]);
    }
}
