//! Furniture with a trick of its own: fireworks, pyramids, stones that vikings hew at, and what lets somebody have an
//! effect.

use super::Room;
use super::adorning::Objection;
use super::intent::Act;
use super::ledger::Entry;
use super::neighbours::is_pool;
use super::plants::{WATERING_CAN, WATERS_FOR};
use super::visitor::{Client, VisitId};
use super::wired::Who;
use crate::furniture::{Goods, ItemId, Nature, Totem, totem_effect};

/// The state of fireworks that are ready to go off, and of those that are going off.
pub(super) const LOADED: &str = "1";
const GOING_OFF: &str = "2";

/// The effects of the helmets of vikings, and how often one hews at a stone until it is done.
const HELMETS: [i32; 2] = [172, 173];
const HEWN: i32 = 5;

/// The states of a pyramid.
const SHUT: &str = "0";
const OPEN: &str = "1";

/// How long the effect of a totem lasts, in seconds.
const TOTEM_LASTS: i32 = 86_400;

/// Somebody is to have an effect among theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endowment {
    /// The effect, by the client's number.
    pub effect: i32,
    /// How many seconds it lasts once they wear it, or zero for good.
    pub lasts: i32,
    /// The box it is in, which is used up. They only wear that one, and it is not among theirs.
    pub from: Option<ItemId>,
}

/// When a pyramid opens or shuts next, in seconds of the room.
#[derive(Debug, Clone, Copy)]
pub(super) struct Tide {
    item: ItemId,
    next: u64,
}

/// So many seconds in cycles, or none for what lasts for good.
pub(super) fn cycles_of(seconds: i32) -> Option<u32> {
    let seconds = u32::try_from(seconds).ok().filter(|&seconds| seconds > 0)?;
    Some(seconds.saturating_mul(2))
}

impl<C: Client> Room<C> {
    /// Somebody uses something with a trick of its own. Whether it has one.
    pub(super) fn use_curio(&mut self, visit: VisitId, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        match item.map(|item| item.definition.kind.nature) {
            Some(Nature::Totem(Totem::Head)) => self.turn_head(visit, id),
            Some(Nature::Totem(Totem::Planet)) => return self.call_on_totem(visit, id),
            Some(Nature::Runestone) => self.hew(visit, id),
            Some(Nature::MysteryBox) => self.try_casket(visit, id),
            Some(Nature::Jukebox) => self.use_jukebox(visit, id, 0),
            Some(Nature::WateringCan) => {
                let lasts = Some(WATERS_FOR);
                self.give(Who::Visitor(visit), Goods::Effect, WATERING_CAN, lasts);
            }
            Some(Nature::MysteryKey) => self.try_key(visit, id),
            Some(Nature::PuzzleBox) => self.push(visit, id),
            Some(Nature::Cannon) => self.light_cannon(visit, id),
            Some(Nature::EffectBox) => self.open_effect(visit, id),
            // The state of water is for what is around it, and not for anybody to change.
            Some(Nature::Water) => return item.is_some_and(is_pool),
            _ => return false,
        }
        true
    }

    /// Somebody sets off fireworks, or walks up to them to do so.
    pub(super) fn launch(&mut self, visit: VisitId, id: ItemId) {
        let Some(rocket) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        if self.check_rights(visit).is_err() && !self.is_near(visit, id) {
            self.approach(visit, rocket.position, Act::Launch(id));
            return;
        }
        if rocket.item.state != LOADED {
            return;
        }
        let lasts = rocket.item.definition.service.burns_for;
        self.use_floor_item(visit, rocket);
        let state = self.ground.arrangement.item(id).map(|i| i.state.as_str());
        if state == Some(GOING_OFF) {
            self.reload_later(id, lasts);
            self.feat_of(visit, "FireworksCharger", 1);
        }
    }

    /// The owner of a stone hews at it, if they have the helmet for that. It is not written down until it is taken away.
    fn hew(&mut self, visit: VisitId, id: ItemId) {
        let Some(stone) = self.ground.arrangement.item(id) else {
            return;
        };
        let is_viking = self.visitor(visit).is_some_and(|visitor| {
            visitor.profile.id == stone.owner.id && HELMETS.contains(&visitor.bearing.effect())
        });
        let hewn = if stone.state.is_empty() {
            Some(0)
        } else {
            stone.state.parse::<i32>().ok()
        };
        if let Some(hewn) = hewn.filter(|&hewn| is_viking && hewn < HEWN) {
            let state = hewn.saturating_add(1).to_string();
            self.ground.arrangement.set_state(id, state);
            self.show_anew(id);
            if hewn.saturating_add(1) == HEWN {
                self.feat_of(visit, "ViciousViking", 1);
            }
        }
    }

    /// Every pyramid opens or shuts whose time has come, if nobody is on it.
    pub(super) fn turn_pyramids(&mut self) {
        let now = self.wired.seconds_open();
        let floor = self.ground.arrangement.floor_items();
        let pyramids = floor.filter(|item| item.item.definition.kind.nature == Nature::Pyramid);
        let pyramids = pyramids.map(|item| (item.item.id, item.position, item.item.state == OPEN));
        let pyramids: Vec<_> = pyramids.collect();
        let is_there = |tide: &Tide| pyramids.iter().any(|&(id, ..)| id == tide.item);
        self.tides.retain(is_there);
        for (id, at, is_open) in pyramids {
            let is_early = |tide: &Tide| tide.item == id && tide.next >= now;
            let is_taken = self.visitors.iter().any(|v| v.unit.position() == at);
            if is_taken || self.tides.iter().any(is_early) {
                continue;
            }
            let state = if is_open { SHUT } else { OPEN };
            self.ground.arrangement.set_state(id, state.to_owned());
            self.show_state(id);
            let longest = self.settings.pyramids_wait.max(1);
            let wait = u64::try_from(self.chance.below(longest)).unwrap_or(0);
            self.tides.retain(|tide| tide.item != id);
            self.tides.push(Tide {
                item: id,
                next: now.saturating_add(1).saturating_add(wait),
            });
        }
    }

    /// The owner of a planet uses it. Whether it is on a whole totem that has an effect for them.
    fn call_on_totem(&mut self, visit: VisitId, id: ItemId) -> bool {
        let Some(planet) = self.ground.arrangement.floor_item(id) else {
            return false;
        };
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        if user != Some(planet.item.owner.id) {
            return false;
        }
        let Some(legs) = self.totem_below(planet, Totem::Legs) else {
            return false;
        };
        let mut there = self.ground.arrangement.at(planet.position);
        let head = there.find(|item| {
            item.item.definition.kind.nature == Nature::Totem(Totem::Head) && item.z > legs.z
        });
        let Some(head) = head else {
            return false;
        };
        let effect = totem_effect(&planet.item.state, &head.item.state, &legs.item.state);
        let Some(effect) = effect else {
            return false;
        };
        let endowment = Endowment {
            effect,
            lasts: TOTEM_LASTS,
            from: None,
        };
        self.ledger.enter(Entry::Endowed(visit, endowment));
        true
    }

    /// Somebody opens a box of theirs with an effect in it.
    fn open_effect(&mut self, visit: VisitId, id: ItemId) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let profile = self.visitor(visit).map(|visitor| &visitor.profile);
        let Some(profile) = profile.filter(|profile| profile.id == item.owner.id) else {
            return;
        };
        if item.state == OPEN || self.is_going(id) {
            return;
        }
        if item.rented_for >= 0 {
            self.ledger
                .enter(Entry::Objected(visit, Objection::BoxIsRented));
            return;
        }
        let effect = item.definition.service.effect_on(profile.gender);
        if effect > 0 {
            let endowment = Endowment {
                effect,
                lasts: 0,
                from: Some(id),
            };
            self.ledger.enter(Entry::Endowed(visit, endowment));
            self.spending.push(id);
        }
    }

    /// The hotel has seen to it: somebody has an effect, and wears it for so many seconds or until they do not. The
    /// box it was in is empty, and gone in a moment. It stays shut if they cannot wear that now, as on a horse.
    pub(super) fn endow(&mut self, visit: VisitId, endowment: Endowment) {
        let Endowment {
            effect,
            lasts,
            from,
        } = endowment;
        self.give(Who::Visitor(visit), Goods::Effect, effect, cycles_of(lasts));
        if let Some(id) = from.filter(|&id| self.is_being_used_up(id)) {
            let wears = self.visitor(visit).map(|visitor| visitor.bearing.effect());
            if wears != Some(effect) {
                self.spent(id, false);
                self.ledger
                    .enter(Entry::Objected(visit, Objection::EffectNotNow));
                return;
            }
            self.ledger.enter(Entry::Discarded(id));
            self.ground.arrangement.set_state(id, OPEN.to_owned());
            self.show_state(id);
            self.clear_away_later(id);
        }
    }
}
