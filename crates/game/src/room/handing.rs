//! What people hold, passed from hand to hand or put away.

use super::Room;
use super::intent::Act;
use super::packet;
use super::visitor::{Client, VisitId};
use super::wired::{Cause, Who};
use crate::furniture::Rule;

impl<C: Client> Room<C> {
    /// Somebody puts away what they hold.
    pub(super) fn put_away(&mut self, visit: VisitId) {
        if self.rules(Rule::HandItems) {
            return;
        }
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.bearing.put_away();
        self.wake(Who::Visitor(visit));
        // A box that waits for them to wake up may have given them something else by now.
        if let Some(visitor) = self.visitor(visit) {
            let held = visitor.bearing.holding();
            self.tell(packet::hand_item(visitor.unit.id(), held));
        }
    }

    /// Somebody goes up to somebody, by the number of their account, to give them what they hold.
    pub(super) fn go_to_give(&mut self, visit: VisitId, user: i32) {
        if self.rules(Rule::HandItems) {
            return;
        }
        let whom = self.visitors.iter().find(|v| v.profile.id == user);
        if let Some((whom, at)) = whom.map(|whom| (whom.visit, whom.unit.position())) {
            self.approach(visit, at, Act::HandTo(whom));
        }
    }

    /// Somebody who has come up to somebody gives them what they hold.
    pub(super) fn hand_to(&mut self, visit: VisitId, whom: VisitId) {
        if self.rules(Rule::HandItems) || self.visitor(whom).is_none() {
            return;
        }
        let Some(giver) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let (unit, from, item) = (
            giver.unit.id(),
            giver.unit.position(),
            giver.bearing.holding(),
        );
        if item <= 0 {
            return;
        }
        let empty = giver.bearing.hold(unit, 0);
        self.tell(empty);
        let Some(taker) = self.visitors.iter_mut().find(|v| v.visit == whom) else {
            return;
        };
        taker.unit.look_at(from);
        let held = taker.bearing.hold(taker.unit.id(), item);
        self.tell_one(whom, packet::handed(unit, item));
        self.tell(held);
        self.befall(Cause::TookItem, Who::Visitor(whom));
    }
}
