//! Riding: getting on a horse that is saddled, being carried about by it, and getting off again.
//!
//! Whoever rides walks as ever, one higher than the ground, and the horse is wherever they are.
//! [`Room::bring_horses`] sees to that each cycle, whatever it was that moved them.

use super::companion::{Companion, Doing};
use super::packet as pet_packet;
use super::{Horse, Looks, PetId};
use crate::room::Who;
use crate::room::intent::{Act, Intent};
use crate::room::ledger::Entry;
use crate::room::visitor::{Client, VisitId};
use crate::room::{Room, packet};
use crate::walking::{Bond, StatusRecord};

impl Companion {
    pub(in crate::room) const fn horse(&self) -> Option<&Horse> {
        match &self.pet.looks {
            Looks::Horse(horse) => Some(horse),
            _ => None,
        }
    }

    /// Whether some user may get on it now.
    pub(super) fn may_be_ridden_by(&self, user: i32) -> bool {
        self.horse().is_some_and(|horse| {
            horse.saddle.is_some()
                && self.rider.is_none()
                && (horse.is_for_all || self.pet.owner.id == user)
        })
    }
}

impl<C: Client> Room<C> {
    /// The horse somebody is on.
    pub(in crate::room) fn horse_of(&self, visit: VisitId) -> Option<&Companion> {
        let mut horses = self.companions.iter();
        horses.find(|companion| companion.rider == Some(visit))
    }

    /// Whether somebody is on a horse.
    pub(in crate::room) fn rides(&self, visit: VisitId) -> bool {
        self.horse_of(visit).is_some()
    }

    /// Whether a pet has somebody on it.
    pub(in crate::room) fn is_ridden(&self, id: PetId) -> bool {
        self.companion(id).is_some_and(|c| c.rider.is_some())
    }

    /// The effect of the saddle somebody is in, which is the only one they can have there.
    pub(in crate::room) fn saddle_effect(&self, visit: VisitId) -> Option<i32> {
        let horse = self.horse_of(visit)?.horse()?;
        Some(horse.saddle.map_or(0, |saddle| saddle.effect))
    }

    /// Somebody gets off the horse they are on, or walks up to one to get on it.
    pub(in crate::room) fn ride_or_get_off(&mut self, visit: VisitId, id: PetId) {
        let Some((visitor, horse)) = self.visitor(visit).zip(self.companion(id)) else {
            return;
        };
        if horse.horse().is_none() {
            return;
        }
        if self.rides(visit) {
            self.dismount(visit, true);
            return;
        }
        let from = visitor.unit.position();
        if !horse.may_be_ridden_by(visitor.profile.id) || !visitor.may_be_sent() {
            return;
        }
        let at = horse.unit.position();
        let Some(goal) = self.ground.square_straight_beside(at, from) else {
            return;
        };
        let act = Act::Mount(id);
        if goal != from {
            self.go_and(visit, goal, act);
        } else if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
            visitor.unit.halt();
            visitor.intent = Some(Intent::new(goal, act));
        }
        self.wait_for_riders();
    }

    /// Has horses stay where they are that somebody comes to get on.
    pub(in crate::room) fn wait_for_riders(&mut self) {
        for visitor in &self.visitors {
            if let Some(Act::Mount(id)) = visitor.intent.map(Intent::act)
                && let Some(horse) = self.companions.iter_mut().find(|c| c.pet.id == id)
                && horse.rider.is_none()
            {
                horse.wait();
            }
        }
    }

    /// Somebody who is beside a horse gets on it, unless somebody else has or they may not any more.
    pub(in crate::room) fn mount(&mut self, visit: VisitId, id: PetId) {
        let Some((visitor, horse)) = self.visitor(visit).zip(self.companion(id)) else {
            return;
        };
        let (from, at) = (visitor.unit.position(), horse.unit.position());
        let may_get_on = horse.may_be_ridden_by(visitor.profile.id) && !visitor.is_travelling;
        if !may_get_on || from.distance(at) > 1.0 || self.rides(visit) {
            return;
        }
        self.with_companion(id, |horse, scene| {
            horse.leave_off(scene);
            horse.unit.get_done();
            horse.unit.stop();
            horse.unit.set_bond(Bond::Carries);
            horse.turn_to(Some(Doing::Carrying));
            horse.rider = Some(visit);
        });
        let effect = self.saddle_effect(visit).unwrap_or_default();
        let now = self.wired.now();
        let horse = self.companions.iter_mut().find(|c| c.pet.id == id);
        let rider = self.visitors.iter_mut().find(|v| v.visit == visit);
        let Some((horse, rider)) = horse.zip(rider) else {
            return;
        };
        self.ledger.enter(Entry::Rode(visit, true));
        rider.unit.get_done();
        rider.unit.set_bond(Bond::Rides);
        rider.unit.place(at, horse.unit.height());
        rider.unit.turn_to(horse.unit.body());
        self.ground.occupied.remove(from);
        self.ground.occupied.insert(at);
        let glow = rider.bearing.wear(rider.unit.id(), effect);
        let (above, below) = (rider.unit.report(now), horse.unit.report(now));
        rider.unit.is_up_to_date();
        horse.unit.is_up_to_date();
        let told = [above, below].map(|record| {
            let record = record.as_slice();
            (!record.is_empty()).then(|| packet::user_status(record))
        });
        let [above, below] = told;
        for packet in [above, Some(glow), below].into_iter().flatten() {
            self.tell(packet);
        }
    }

    /// Somebody gets off their horse, and steps aside if they are to.
    pub(in crate::room) fn dismount(&mut self, visit: VisitId, steps_aside: bool) {
        let now = self.wired.now();
        let Some(horse) = self.companions.iter_mut().find(|c| c.rider == Some(visit)) else {
            return;
        };
        let id = horse.pet.id;
        self.ledger.enter(Entry::Rode(visit, false));
        horse.set_free();
        let height = horse.unit.height();
        let below = horse.unit.report(now);
        self.end_jump(id);
        let Some(rider) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        rider.unit.set_bond(Bond::None);
        rider.unit.stop();
        rider.unit.stand_at(height);
        let above = rider.unit.report(now);
        let glow = rider.bearing.wear(rider.unit.id(), 0);
        if steps_aside && let Some(aside) = self.ground.first_beside(rider.unit.position()) {
            self.ground.drive(&mut rider.unit, aside);
        }
        self.tell(glow);
        for record in [below, above].into_iter().flatten() {
            self.tell(packet::user_status(&[record]));
        }
    }

    /// A horse is rid of whoever is on it, if anybody is.
    pub(super) fn throw_off(&mut self, id: PetId, steps_aside: bool) {
        if let Some(rider) = self.companion(id).and_then(|horse| horse.rider) {
            self.dismount(rider, steps_aside);
        }
    }

    /// Has every horse be under whoever is on it, and adds those that have moved.
    pub(in crate::room) fn bring_horses(&mut self, moved: &mut Vec<Who>) {
        for horse in &mut self.companions {
            let Some(visit) = horse.rider else {
                continue;
            };
            let Some(rider) = self.visitors.iter().find(|v| v.visit == visit) else {
                horse.set_free();
                continue;
            };
            let from = horse.unit.position();
            if horse.unit.follow(&rider.unit) {
                self.ground.occupied.remove(from);
                self.ground.occupied.insert(horse.unit.position());
                moved.push(Who::Pet(horse.pet.id));
            }
        }
    }

    /// Does so, and tells everybody.
    pub(in crate::room) fn bring_horses_at_once(&mut self) {
        let mut moved = Vec::new();
        self.bring_horses(&mut moved);
        let now = self.wired.now();
        let records = moved.into_iter();
        let records = records.filter_map(|who| self.unit_of_mut(who)?.report(now));
        let records: Vec<StatusRecord> = records.collect();
        if !records.is_empty() {
            self.tell(packet::user_status(&records));
        }
    }

    /// Shows somebody how a pet is, and whether they are on it or may be.
    pub(in crate::room) fn inspect_pet(&self, visit: VisitId, id: PetId, now: i64) {
        if let Some((visitor, companion)) = self.visitor(visit).zip(self.companion(id)) {
            let may_ride = companion.may_be_ridden_by(visitor.profile.id);
            let rides = companion.rider == Some(visit);
            let packet = pet_packet::information(&companion.pet, now, may_ride, rides);
            self.tell_one(visit, packet);
        }
    }
}
