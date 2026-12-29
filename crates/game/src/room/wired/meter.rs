//! How much wired may do, so that no stack can keep a room, and with it the others, from running.

use std::collections::{BTreeMap, VecDeque};

use super::event::Cause;
use super::monitor::MonitorRules;
use crate::room::visitor::VisitId;

/// How many cycles are counted together: a second.
const SECOND: u64 = 2;

/// The same in pulses.
const SECOND_IN_PULSES: u64 = 20;

/// How many things of one sort one person may set wired off with in a second.
const BY_ONE_PERSON: u32 = 5;

/// What people have done is gone through for what counts no more once there is this much of it, or twice as much as was
/// left then.
const LOOKED_THROUGH_AT: usize = 64;

/// How much work it is to call a stack.
pub(super) const CALL: u32 = 10;

/// How many stacks may go off because of one that did.
pub(super) const STACKS_IN_A_CHAIN: u32 = 500;

/// How much furniture and how many people they may be about, all together.
pub(super) const TARGETS_IN_A_CHAIN: u32 = 25_000;

/// Whether something may set wired off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Admission {
    /// It may.
    Granted,
    /// There has been too much already, and this is what of. Nobody has been told of that yet.
    Refused(Excess),
    /// The same, and it is known.
    RefusedAgain,
}

impl Admission {
    /// Whether it may.
    pub(super) const fn is_granted(self) -> bool {
        matches!(self, Self::Granted)
    }
}

/// What there has been too much of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Excess {
    /// Something of one sort that happened: so many times.
    OfOneSort(u32),
    /// What wired has done to itself.
    ByWired,
    /// What time has set off.
    ByTime,
}

/// How often something has been, and whether it is known that this was too often.
#[derive(Debug, Clone, Copy, Default)]
struct Count {
    so_far: u32,
    is_known: bool,
}

impl Count {
    /// Counts one more, and says whether there may be that many.
    fn admits(&mut self, most: u32, excess: impl FnOnce(u32) -> Excess) -> Admission {
        self.so_far = self.so_far.saturating_add(1);
        if self.so_far <= most {
            return Admission::Granted;
        }
        if std::mem::replace(&mut self.is_known, true) {
            Admission::RefusedAgain
        } else {
            Admission::Refused(excess(self.so_far))
        }
    }
}

/// Counts what sets wired off.
#[derive(Debug, Default)]
pub(super) struct Meter {
    /// The cycle the second began in.
    since: u64,
    /// What people have done, by the pulse that the second of each began in.
    by_person: BTreeMap<(VisitId, Cause), (u64, u32)>,
    /// How much of that there is when it is gone through again.
    looked_through_at: usize,
    by_wired: Count,
    by_time: Count,
    /// The cycle in which the while began that things of one sort are counted for.
    sorts_since: u64,
    by_sort: BTreeMap<Cause, Count>,
}

impl Meter {
    /// Comes to a cycle. What was counted is forgotten once a second is over, and things of one sort are once so many
    /// cycles are.
    pub(super) fn come_to(&mut self, cycle: u64, cycles_for_sorts: u64) {
        if cycle >= self.since + SECOND {
            self.since = cycle;
            self.by_wired = Count::default();
            self.by_time = Count::default();
        }
        if cycle >= self.sorts_since + cycles_for_sorts {
            self.sorts_since = cycle;
            self.by_sort.clear();
        }
    }

    /// Whether somebody may set wired off with something of this sort in a pulse. A second begins for them when they
    /// do so.
    pub(super) fn admits_person(&mut self, (visit, cause): (VisitId, Cause), now: u64) -> bool {
        let counts = |since: u64| now < since + SECOND_IN_PULSES;
        // Not every time: in a full room there are thousands of steps in every cycle, and thousands of these.
        if self.by_person.len() >= self.looked_through_at.max(LOOKED_THROUGH_AT) {
            self.by_person.retain(|_, (since, _)| counts(*since));
            self.looked_through_at = self.by_person.len().saturating_mul(2);
        }
        let (since, so_far) = self.by_person.entry((visit, cause)).or_insert((now, 0));
        if !counts(*since) {
            (*since, *so_far) = (now, 0);
        }
        count(so_far, 1, BY_ONE_PERSON)
    }

    /// Whether something of this sort may set it off, of which there may be as many as the rules say. Nobody is told of it if there are too
    /// many because of what `somebody` does.
    pub(super) fn admits(
        &mut self,
        cause: Cause,
        (is_by_wired, is_by_somebody): (bool, bool),
        rules: &MonitorRules,
    ) -> Admission {
        match cause {
            Cause::Time => self.by_time.admits(rules.timers, |_| Excess::ByTime),
            _ if is_by_wired && cause.is_of_wired() => self.admits_call(rules),
            _ => {
                let count = self.by_sort.entry(cause).or_default();
                let was_known = count.is_known;
                let admission = count.admits(rules.events, Excess::OfOneSort);
                if is_by_somebody && !was_known && !admission.is_granted() {
                    count.is_known = false;
                    return Admission::RefusedAgain;
                }
                admission
            }
        }
    }

    /// Whether it may call a stack.
    pub(super) fn admits_call(&mut self, rules: &MonitorRules) -> Admission {
        self.by_wired.admits(rules.signals, |_| Excess::ByWired)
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

/// What a chain has had too much of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    /// Stacks.
    Stacks,
    /// Furniture and people they were about.
    Targets,
}

impl Chain {
    /// Whether one was too many already.
    pub(super) const fn is_at_an_end(self) -> bool {
        self.is_at_an_end
    }

    /// Lets one more go off that is about so many.
    ///
    /// # Errors
    ///
    /// Why it may not. No other may after that either.
    pub(super) fn admit(&mut self, targets: usize) -> Result<(), End> {
        let targets = u32::try_from(targets).unwrap_or(u32::MAX);
        let admitted = if !count(&mut self.stacks, 1, STACKS_IN_A_CHAIN) {
            Err(End::Stacks)
        } else if !count(&mut self.targets, targets, TARGETS_IN_A_CHAIN) {
            Err(End::Targets)
        } else {
            Ok(())
        };
        self.is_at_an_end |= admitted.is_err();
        admitted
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
    use super::{Admission, Excess, Meter, Ration};
    use crate::room::visitor::VisitId;
    use crate::room::wired::event::Cause;
    use crate::room::wired::monitor::MonitorRules;

    /// There may be so many things of one sort.
    fn at_most(events: u32) -> MonitorRules {
        MonitorRules {
            events,
            ..MonitorRules::default()
        }
    }

    #[test]
    fn everybody_in_a_full_room_is_counted_for_themselves() {
        let mut meter = Meter::default();
        let mut step =
            |visit, now| meter.admits_person((VisitId::new(visit), Cause::WalkedOn), now);
        for now in 0..60 {
            // The second of each begins with their first step in it, and of its twenty five are heard.
            let heard = (1..=300).filter(|&visit| step(visit, now)).count();
            assert_eq!(heard, if now % 20 < 5 { 300 } else { 0 }, "{now}");
        }
    }

    #[test]
    fn one_person_sets_off_no_more_than_five_a_second() {
        let (mut meter, visit) = (Meter::default(), VisitId::new(1));
        for _ in 0..5 {
            assert!(meter.admits_person((visit, Cause::Said), 7));
        }
        assert!(!meter.admits_person((visit, Cause::Said), 7));
        assert!(meter.admits_person((visit, Cause::Clicked), 20));
        assert!(meter.admits_person((VisitId::new(2), Cause::Said), 7));

        meter.come_to(2, 2);
        assert!(!meter.admits_person((visit, Cause::Said), 26));
        assert!(meter.admits_person((visit, Cause::Said), 27));
    }

    #[test]
    fn too_much_of_one_sort_is_known_once_and_not_because_of_somebody() {
        let mut meter = Meter::default();
        let walk = |meter: &mut Meter, is_by_somebody| {
            meter.admits(Cause::WalkedOn, (false, is_by_somebody), &at_most(2))
        };
        assert!(walk(&mut meter, true).is_granted());
        assert!(walk(&mut meter, false).is_granted());
        assert_eq!(walk(&mut meter, true), Admission::RefusedAgain);
        let excess = Excess::OfOneSort(4);
        assert_eq!(walk(&mut meter, false), Admission::Refused(excess));
        assert_eq!(walk(&mut meter, false), Admission::RefusedAgain);

        meter.come_to(3, 4);
        assert!(!walk(&mut meter, false).is_granted());
        meter.come_to(4, 4);
        assert!(walk(&mut meter, false).is_granted());
    }

    #[test]
    fn signals_and_calls_are_counted_together_and_apart_from_all_else() {
        let mut meter = Meter::default();
        let rules = MonitorRules {
            signals: 7,
            ..at_most(5)
        };
        for _ in 0..7 {
            assert!(
                meter
                    .admits(Cause::Signalled, (true, false), &rules)
                    .is_granted()
            );
        }
        assert_eq!(
            meter.admits_call(&rules),
            Admission::Refused(Excess::ByWired)
        );
        let collided = meter.admits(Cause::Collided, (true, false), &rules);
        assert!(collided.is_granted());
        meter.come_to(2, 2);
        assert!(meter.admits_call(&rules).is_granted());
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
