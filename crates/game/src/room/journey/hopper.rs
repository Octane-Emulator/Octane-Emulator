//! Hoppers, which take people to any other of their kind.
//!
//! Nobody can walk into one. Whoever is before it and uses it glides into it, and comes out of another that the hotel
//! picks. Unlike the partner of a teleporter that is another one each time, so the hotel is asked even if it is here.

use super::{FLASHES_FOR, Journey, Lead, Step};
use crate::furniture::{ItemId, Stage, Teleporter};
use crate::room::Room;
use crate::room::clock::Countdown;
use crate::room::ledger::Entry;
use crate::room::packet as room_packet;
use crate::room::visitor::{Client, VisitId};
use crate::walking::Status;

/// How many cycles until whoever has used a hopper is in it, stands still there, and is about to be away.
const TAKES_AFTER: u32 = 1;
const GLIDES_FOR: u32 = 2;
const STANDS_FOR: u32 = 1;
/// How long it takes from one hopper to the other.
const IS_AWAY_FOR: u32 = 1;
/// How long until a hopper opens for whoever has got there, and how long until they step out.
const OPENS_AFTER: u32 = 1;
const LEAVES_AFTER: u32 = 1;
/// How long the one they have come from flashes.
const FLASHES_BEHIND: u32 = 1;

/// How far somebody is with a hopper.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hop {
    /// They stand before it, and it is open.
    Before,
    /// They glide into it.
    Gliding,
    /// They stand in it.
    Standing,
    /// They are in the one they come out of, or cannot get away from the one they are in.
    Shut,
    /// The same, and it is open.
    Open,
}

impl<C: Client> Room<C> {
    /// Somebody uses a hopper. If they are not before it they walk there, and have to use it again.
    pub(super) fn use_hopper(&mut self, visit: VisitId, id: ItemId, which: Teleporter) {
        let Some(visitor) = self.visitor(visit) else {
            return;
        };
        match which {
            Teleporter::CostumeHopper if visitor.bearing.effect() <= 0 => {
                return self.tell_one(visit, room_packet::hopper_wants_a_costume());
            }
            Teleporter::ClubHopper if !visitor.keys.is_in_club => {
                return self.tell_one(visit, room_packet::hopper_is_for_the_club());
            }
            _ => {}
        }
        let has_states = |room: &Self| {
            room.ground
                .arrangement
                .item(id)
                .is_some_and(|i| i.definition.states > 1)
        };
        if has_states(self) {
            self.notice_change(visit, id);
        }
        let Some(hopper) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let (at, is_idle) = (hopper.position, hopper.item.stage == Stage::Untouched);
        let Some(before) = self.ground.layout.step(at, hopper.rotation, 0) else {
            return;
        };
        let is_free = is_idle && !self.visitors.iter().any(|v| v.unit.position() == at);
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        if visitor.cycles_to_go.is_some() {
            return;
        }
        if visitor.unit.position() != before || visitor.is_travelling || !is_free {
            self.ground.drive(&mut visitor.unit, before);
            return;
        }
        visitor.is_travelling = true;
        self.give_up_journey(visit);
        self.show_door(id, Stage::Open);
        self.set_out(visit, id, Step::Hop(Hop::Before), TAKES_AFTER);
    }

    pub(in crate::room) fn is_hopper(&self, id: ItemId) -> bool {
        self.teleporter_of(id).is_some_and(Teleporter::is_hopper)
    }

    pub(super) fn hop_on(&mut self, mut journey: Journey, hop: Hop) -> Option<Journey> {
        let visit = journey.visit;
        match hop {
            Hop::Before => {
                let Some(hopper) = self.ground.arrangement.floor_item(journey.by) else {
                    self.let_go(visit);
                    return None;
                };
                let (at, height) = (hopper.position, hopper.z);
                let facing = hopper.rotation.opposite();
                let unit = &mut self.traveller(visit)?.unit;
                let glide = unit.glide(at, height, facing);
                self.put(visit, at, height, facing);
                self.afterwards.push(glide);
                journey.step = Step::Hop(Hop::Gliding);
                journey.left = Countdown::of(GLIDES_FOR);
            }
            Hop::Gliding => {
                let now = self.wired.now();
                let record = self.traveller(visit).and_then(|visitor| {
                    visitor.unit.clear_status(Status::Move);
                    visitor.unit.report(now)
                });
                if let Some(record) = record {
                    self.tell(room_packet::user_status(&[record]));
                }
                journey.step = Step::Hop(Hop::Standing);
                journey.left = Countdown::of(STANDS_FOR);
            }
            Hop::Standing => {
                let Some(hopper) = self.ground.arrangement.floor_item(journey.by) else {
                    self.let_go(visit);
                    return None;
                };
                let kind = hopper.item.definition.id;
                self.ledger.enter(Entry::Hopped(visit, journey.by, kind));
                journey.step = Step::Leaving(None);
            }
            Hop::Shut => {
                self.ground.arrangement.set_stage(journey.by, Stage::Open);
                self.show_anew(journey.by);
                journey.step = Step::Hop(Hop::Open);
                journey.left = Countdown::of(LEAVES_AFTER);
            }
            Hop::Open => {
                self.hop_out(&journey);
                return None;
            }
        }
        Some(journey)
    }

    /// The hotel has picked where a hopper leads this time.
    pub(super) fn lead_hopper(&mut self, mut journey: Journey, lead: Lead) -> Journey {
        if lead == Lead::Nowhere {
            return self.stay_in_hopper(journey);
        }
        self.flare(journey.by, true);
        journey.step = Step::Leaving(Some(lead));
        journey.left = Countdown::of(IS_AWAY_FOR);
        journey
    }

    /// Somebody in a hopper is away.
    pub(super) fn leave_hopper(&mut self, mut journey: Journey, lead: Lead) -> Journey {
        let landing = match lead {
            Lead::Away => {
                self.shut_later(journey.by, FLASHES_BEHIND);
                self.ledger.enter(Entry::Departed(journey.visit));
                journey.step = Step::Gone;
                return journey;
            }
            Lead::Here(to) => self.landing_on(to).map(|landing| (to, landing)),
            Lead::Nowhere | Lead::Barred => None,
        };
        let Some((to, (at, height, facing))) = landing else {
            return self.stay_in_hopper(journey);
        };
        self.flare(to, true);
        self.put(journey.visit, at, height, facing);
        self.shut_later(journey.by, FLASHES_BEHIND);
        self.count_hop(journey.visit, to);
        journey.by = to;
        journey.step = Step::Hop(Hop::Shut);
        journey.left = Countdown::of(OPENS_AFTER);
        journey
    }

    /// Somebody comes in by a hopper.
    pub(super) fn come_out_of_hopper(&mut self, visit: VisitId, id: ItemId) {
        self.flare(id, true);
        if let Some(visitor) = self.traveller(visit) {
            visitor.is_travelling = true;
        }
        self.set_out(visit, id, Step::Hop(Hop::Shut), OPENS_AFTER);
        self.count_hop(visit, id);
    }

    fn count_hop(&self, visit: VisitId, to: ItemId) {
        if self.teleporter_of(to) == Some(Teleporter::CostumeHopper) {
            self.feat_of(visit, "CostumeHopper", 1);
        }
    }

    /// Somebody gets nowhere from the hopper they are in, and is to step out of it again. They are free to go already.
    fn stay_in_hopper(&mut self, mut journey: Journey) -> Journey {
        self.reset_hopper(journey.by);
        self.let_go(journey.visit);
        journey.step = Step::Hop(Hop::Shut);
        journey.left = Countdown::of(OPENS_AFTER);
        journey
    }

    /// Nobody is in a hopper any more. It is told of as if it were new.
    pub(super) fn reset_hopper(&mut self, id: ItemId) {
        self.ground.arrangement.set_stage(id, Stage::Untouched);
        self.show_anew(id);
    }

    fn hop_out(&mut self, journey: &Journey) {
        self.let_go(journey.visit);
        let Some(hopper) = self.ground.arrangement.floor_item(journey.by) else {
            return;
        };
        let before = self.ground.layout.step(hopper.position, hopper.rotation, 0);
        if let Some(before) = before
            && let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == journey.visit)
        {
            self.ground.drive(&mut visitor.unit, before);
        }
        self.shut_later(journey.by, FLASHES_FOR);
    }
}
