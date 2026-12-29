//! What people do that the others see: they wave, laugh, dance, hold up a sign, sit down and get up.
//!
//! Whatever anybody does this way is something that wired hears of, and remembers for a moment. That goes for sitting down
//! as well when somebody comes to a chair, and for getting up when they walk away from one.

use super::goal::Goal;
use super::order::Order;
use super::visitor::{Client, VisitId, Visitor};
use super::wired::{Cause, Event, Who};
use super::{Room, packet};
use crate::furniture::details::{Details, Votes};
use crate::furniture::wired::Action;
use crate::furniture::{ItemId, Shown};
use crate::walking::{Status, StatusRecord};

/// For how many pulses somebody is still found for something they have done.
const REMEMBERED_FOR: u64 = 100;

/// The same for a thumb that goes up, which is over sooner.
const RESPECT_REMEMBERED_FOR: u64 = 50;

/// For how many pulses a condition still sees that somebody has waved, shown their thumb or gone to sleep.
const SEEN_FOR: u64 = 40;

/// The number of a wave, which ends a dance.
const WAVE: i32 = 1;

/// The number of falling asleep.
const FALL_ASLEEP: i32 = 5;

/// Something somebody does by a button of their client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gesture {
    /// They do something once, by the client's number for it. See [`act`](Self::act).
    Act(i32),
    /// They dance, by the client's number for the dance. Zero is none.
    Dance(u8),
    /// They hold up the sign of this number.
    Sign(u8),
    /// They sit down where they are, or get up.
    Rest {
        /// Whether they sit down.
        sits: bool,
    },
}

impl Gesture {
    /// The last of the dances.
    const LAST_DANCE: i32 = 4;

    /// The one thing people do that is not among the first few.
    const SIX_SEVEN: i32 = 67;

    /// What the client knows by a number, if there is any such thing.
    #[must_use]
    pub const fn act(number: i32) -> Option<Self> {
        match number {
            0..=7 | Self::SIX_SEVEN => Some(Self::Act(number)),
            _ => None,
        }
    }

    /// The dance of a number, if there is one.
    #[must_use]
    pub fn dance(number: i32) -> Option<Self> {
        let dance = Some(number).filter(|&number| number <= Self::LAST_DANCE);
        dance
            .and_then(|dance| u8::try_from(dance).ok())
            .map(Self::Dance)
    }

    /// The sign of a number, if there is one.
    #[must_use]
    pub fn sign(number: i32) -> Option<Self> {
        Action::sign(number).map(Self::Sign)
    }

    /// Whether only those in the club may do it. From anybody else nobody sees any of it.
    const fn is_for_the_club(self) -> bool {
        match self {
            Self::Act(number) => matches!(number, 2 | 3 | 4 | 6 | Self::SIX_SEVEN),
            Self::Dance(dance) => dance > 1,
            Self::Sign(_) | Self::Rest { .. } => false,
        }
    }
}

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

impl<C> Visitor<C> {
    /// Takes down the sign they hold up, which everybody is told of now if they can be told of anything.
    pub(super) fn lower_sign(&mut self, now: u64) -> Option<StatusRecord> {
        self.unit.status(Status::Sign)?;
        let was_due = self.unit.is_to_be_told();
        let record = self.unit.report(now)?;
        self.unit.clear_status(Status::Sign);
        if !was_due {
            self.unit.is_up_to_date();
        }
        Some(record)
    }
}

impl<C: Client> Room<C> {
    /// Somebody does something by a button of their client.
    pub(super) fn gesture(&mut self, visit: VisitId, gesture: Gesture) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        if gesture.is_for_the_club() && !visitor.keys.is_in_club {
            return;
        }
        match gesture {
            Gesture::Act(number) => self.show_doing(visit, number),
            Gesture::Dance(dance) => self.take_to_dancing(visit, dance),
            Gesture::Sign(sign) => self.hold_up(visit, sign),
            Gesture::Rest { sits } => {
                self.order(visit, if sits { Order::SitDown } else { Order::Stand });
                self.wake(Who::Visitor(visit));
            }
        }
    }

    /// Somebody does something once, and everybody sees it.
    fn show_doing(&mut self, visit: VisitId, number: i32) {
        if number == FALL_ASLEEP {
            self.order(visit, Order::Sleep);
        } else {
            self.wake(Who::Visitor(visit));
        }
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let (unit, user) = (visitor.unit.id(), visitor.profile.id);
        self.tell(packet::action(unit, number));
        if number == WAVE {
            self.stop_dancing(Who::Visitor(visit));
            self.strive_for(user, Goal::Wave);
        }
        let action = match number {
            1 => Action::Wave,
            2 => Action::Kiss,
            3 => Action::Laugh,
            7 => Action::Respect,
            FALL_ASLEEP => Action::Asleep,
            _ => return,
        };
        self.has_acted(visit, action);
    }

    /// Somebody dances, or stops. Whoever dances that already does no more than before, but wired hears of it once more.
    fn take_to_dancing(&mut self, visit: VisitId, dance: u8) {
        self.wake(Who::Visitor(visit));
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let (unit, user) = (visitor.unit.id(), visitor.profile.id);
        if visitor.bearing.dancing() != i32::from(dance) {
            let danced = visitor.bearing.is_dancing();
            let packet = visitor.bearing.dance(unit, dance.into());
            self.tell(packet);
            self.notice_dancing(visit, danced, dance > 0);
            if dance > 0 {
                self.strive_for(user, Goal::Dance);
            }
        }
        if dance > 0 {
            self.has_acted(visit, Action::Dance(Some(dance)));
        }
    }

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

    /// Somebody holds up a sign. Everybody sees it at the next cycle, and it counts wherever there is a vote.
    fn hold_up(&mut self, visit: VisitId, sign: u8) {
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let user = visitor.profile.id;
        let was_due = visitor.unit.is_to_be_told();
        visitor.unit.set_status(Status::Sign, sign.to_string());
        if !was_due {
            visitor.unit.is_up_to_date();
        }
        self.wake(Who::Visitor(visit));
        self.has_acted(visit, Action::Sign(Some(sign)));
        self.count_sign(user, sign);
    }

    /// Somebody has done something, which wired remembers for a moment and hears of.
    pub(super) fn has_acted(&mut self, visit: VisitId, action: Action) {
        let now = self.wired.now();
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.doings.note(action, now);
            self.happen(Event::acted(Who::Visitor(visit), action));
        }
    }

    /// Counts a sign wherever there is a vote, once for each person until that begins anew.
    fn count_sign(&mut self, user: i32, sign: u8) {
        if !Votes::is_vote(sign) {
            return;
        }
        let counters = self.ground.arrangement.floor_items().filter(|item| {
            item.item.definition.kind.shown == Shown::Details(Details::Votes)
                && Votes::read(&item.item.state).is_open()
        });
        let counters: Vec<ItemId> = counters.map(|item| item.item.id).collect();
        for id in counters {
            let voters = self.voters.entry(id).or_default();
            if voters.insert(user)
                && let Some(item) = self.ground.arrangement.item(id)
            {
                let state = Votes::read(&item.state).with(sign).state();
                self.adorn_with(id, state);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Doings, Gesture};
    use crate::furniture::wired::Action;

    #[test]
    fn there_is_no_gesture_by_most_numbers() {
        assert_eq!(Gesture::act(7), Some(Gesture::Act(7)));
        assert_eq!(Gesture::act(67), Some(Gesture::Act(67)));
        assert_eq!([-1, 8, 66].map(Gesture::act), [None; 3]);
        assert_eq!([-1, 5].map(Gesture::dance), [None; 2]);
        assert_eq!(Gesture::dance(4), Some(Gesture::Dance(4)));
        assert_eq!([-1, 18].map(Gesture::sign), [None; 2]);
    }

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
