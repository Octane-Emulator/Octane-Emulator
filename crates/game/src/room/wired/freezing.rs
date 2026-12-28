//! Holding people where they are.
//!
//! Whoever is held has an effect on them, and goes nowhere until they are let go, whatever they click. Wired
//! can still move them. Being taken somewhere else sets them free, if whoever held them wanted it so.

use super::Job;
use super::event::Who;
use crate::furniture::Goods;
use crate::furniture::wired::Freeze;
use crate::room::visitor::{Client, VisitId};
use crate::room::{Room, packet};
use crate::walking::Status;

impl<C: Client> Room<C> {
    /// Whether somebody is held where they are.
    pub(in crate::room) fn is_frozen(&self, visit: VisitId) -> bool {
        self.wired.frozen.contains_key(&visit)
    }

    /// Holds somebody where they are, or on the square they are stepping onto.
    pub(super) fn freeze(&mut self, visit: VisitId, how: Freeze) {
        let now = self.wired.seen();
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let unit = &mut visitor.unit;
        let was_walking = unit.is_walking() || unit.status(Status::Move).is_some();
        unit.stop();
        unit.allow_walking(false);
        let record = if was_walking {
            unit.tell_again();
            unit.report(now)
        } else {
            None
        };
        self.wired.frozen.insert(visit, how);
        self.give(Who::Visitor(visit), Goods::Effect, how.glow.into(), None);
        if let Some(record) = record {
            self.tell(packet::user_status(&[record]));
        }
    }

    /// Lets somebody go when the next cycle begins, if they are held.
    pub(super) fn thaw_soon(&mut self, visit: VisitId) {
        if self.is_frozen(visit) {
            let due = self.wired.clock.next_cycle();
            self.wired.plan(due, Job::Thaw(visit));
        }
    }

    /// Lets somebody go, if they are held.
    pub(super) fn thaw(&mut self, visit: VisitId) {
        if let Some((unit, effect)) = self.set_free(visit) {
            self.tell(packet::effect(unit, effect));
        }
    }

    /// Somebody is about to be somewhere else, which may set them free. Clients are not told what they wear
    /// then: they glow already, and are told when that is over.
    pub(in crate::room) fn thaw_elsewhere(&mut self, who: Who) {
        if let Who::Visitor(visit) = who
            && let Some(how) = self.wired.frozen.get(&visit)
            && how.ends_elsewhere
        {
            self.set_free(visit);
        }
    }

    /// Has somebody be free to walk who has been put somewhere, unless they are held.
    pub(in crate::room) fn free_to_walk(&mut self, who: Who) {
        let is_held = matches!(who, Who::Visitor(visit) if self.is_frozen(visit));
        if let Some(unit) = self.unit_of_mut(who) {
            unit.allow_walking(!is_held);
        }
    }

    /// Lets somebody go. The effect they had on them for it comes off, but not one they have put on since. Whoever is in a
    /// team wears its colours again.
    /// Says who they are in the room and what they wear now, if that has changed.
    fn set_free(&mut self, visit: VisitId) -> Option<(i32, i32)> {
        let how = self.wired.frozen.remove(&visit)?;
        let colours = self.team_effect(visit);
        let visitor = self.visitors.iter_mut().find(|v| v.visit == visit)?;
        visitor.unit.stop();
        visitor.unit.allow_walking(true);
        (visitor.bearing.effect() == i32::from(how.glow)).then(|| {
            visitor.bearing.set_effect(colours);
            (visitor.unit.id(), colours)
        })
    }
}
