//! What wired makes of what people [do](super::gesture) for the others to see: that they wave, laugh, dance, hold up a
//! sign, sit down and get up.
//!
//! Whatever anybody does this way is something that wired hears of, and remembers for a moment. That goes for sitting down
//! as well when somebody comes to a chair, and for getting up when they walk away from one.

use super::Room;
use super::visitor::{Client, VisitId};
use super::wired::{Cause, Event, Who};
use crate::furniture::wired::Action;

/// For how many pulses somebody is still found for something they have done.
const REMEMBERED_FOR: u64 = 100;

/// The same for a thumb that goes up, which is over sooner.
const RESPECT_REMEMBERED_FOR: u64 = 50;

/// For how many pulses a condition still sees that somebody has waved, shown their thumb or gone to sleep.
const SEEN_FOR: u64 = 40;

/// What somebody has done, as long as wired remembers it, each with the pulse that was in.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Doings {
    /// The last thing, but for what is over as soon as it is seen.
    lately: Option<(Action, u64)>,
    /// When they last waved, showed their thumb or went to sleep. Nothing else they do hides that.
    shown: Option<(Action, u64)>,
}

impl Doings {
    /// They do something.
    pub(super) const fn note(&mut self, action: Action, now: u64) {
        if !matches!(action, Action::Kiss | Action::Laugh | Action::Dance(_)) {
            self.lately = Some((action, now));
        }
        if matches!(action, Action::Wave | Action::Respect | Action::Asleep) {
            self.shown = Some((action, now));
        }
    }

    /// What a selector still finds them for.
    pub(super) fn lately(self, now: u64) -> Option<Action> {
        let (action, at) = self.lately?;
        let lasts = if action == Action::Respect {
            RESPECT_REMEMBERED_FOR
        } else {
            REMEMBERED_FOR
        };
        (now <= at + lasts).then_some(action)
    }

    /// What a condition still sees.
    pub(super) fn shown(self, now: u64) -> Option<Action> {
        let (action, at) = self.shown?;
        (now < at + SEEN_FOR).then_some(action)
    }
}

impl<C: Client> Room<C> {
    /// Lets wired know if somebody has begun to dance, or stopped.
    pub(super) fn notice_dancing(&mut self, visit: VisitId, before: bool, after: bool) {
        match (before, after) {
            (false, true) => self.befall(Cause::BeganDancing, Who::Visitor(visit)),
            (true, false) => self.befall(Cause::StoppedDancing, Who::Visitor(visit)),
            _ => {}
        }
    }

    /// Somebody falls asleep, which ends their dance.
    pub(super) fn fall_asleep(&mut self, visit: VisitId) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.idleness.doze();
        let unit = visitor.unit.id();
        self.stop_dancing(Who::Visitor(visit));
        // A box that waits for the end of a dance may have woken them already.
        let is_asleep = self.visitor(visit).is_some_and(|v| v.idleness.is_asleep());
        self.tell_idle(unit, is_asleep);
        self.befall(Cause::DozedOff, Who::Visitor(visit));
    }

    /// Somebody has done something, which wired remembers for a moment and hears of.
    pub(super) fn has_acted(&mut self, visit: VisitId, action: Action) {
        let now = self.wired.now();
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.doings.note(action, now);
            self.happen(Event::acted(Who::Visitor(visit), action));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Doings;
    use crate::furniture::wired::Action;

    #[test]
    fn a_wave_is_seen_for_two_seconds_whatever_comes_after_it() {
        let mut doings = Doings::default();
        doings.note(Action::Wave, 10);
        doings.note(Action::Sit, 20);
        assert_eq!(doings.shown(49), Some(Action::Wave));
        assert_eq!(doings.shown(50), None);
        assert_eq!(doings.lately(120), Some(Action::Sit));
        assert_eq!(doings.lately(121), None);
    }

    #[test]
    fn a_laugh_hides_nothing_and_a_thumb_is_forgotten_sooner() {
        let mut doings = Doings::default();
        doings.note(Action::Respect, 0);
        doings.note(Action::Laugh, 1);
        doings.note(Action::Dance(Some(2)), 1);
        assert_eq!(doings.lately(50), Some(Action::Respect));
        assert_eq!(doings.lately(51), None);
    }
}
