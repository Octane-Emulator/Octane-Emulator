//! Furniture that does something with whoever steps onto it: traps that hold them, slopes, equipment to work out on,
//! tiles that give an effect or take it away, and ways out.

use std::collections::{BTreeMap, BTreeSet};

use super::Room;
use super::chat::Echoes;
use super::clock::Countdown;
use super::feat::FeatRules;
use super::gesture::Stage;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use super::wired::Who;
use crate::floor::{Direction, Position};
use crate::furniture::details::{Details, Values};
use crate::furniture::{Conduct, FloorItem, Goods, ItemId, Nature, PetFixture, Shown, Tread};

/// The state of a trap that catches nobody, and of equipment that nobody is on.
const AT_REST: &str = "0";

/// The effect of a snowboard.
const SNOWBOARD: i32 = 97;

/// How long a trap holds somebody that the hotel says nothing of, in milliseconds.
const HOLDS_FOR: u32 = 3000;

/// What the hotel has settled about single sorts of furniture.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Gear {
    /// How long traps hold people, by the names of the traps and in milliseconds. Zero is as long as usual.
    pub traps: BTreeMap<String, u32>,
    /// The equipment, by name, on which one faces whichever way one likes.
    pub turns_freely: BTreeSet<String>,
    /// The lowest rank that may wear an effect, of those that are not for everybody.
    pub reserved: BTreeMap<i32, i32>,
    /// What furniture has to do with chat.
    pub echoes: Echoes,
    /// What it counts for to use some.
    pub feats: FeatRules,
    /// What makes a room one for shows, if any does.
    pub stage: Option<Stage>,
}

/// Somebody is in a trap.
#[derive(Debug)]
pub(super) struct Snared {
    visit: VisitId,
    /// The effect they had before, and have again after.
    effect: i32,
    left: Countdown,
}

impl<C: Client> Room<C> {
    /// Whether something is a trap.
    pub(super) fn is_trap(&self, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        item.is_some_and(|item| item.definition.kind.tread == Tread::Trap)
    }

    /// Somebody has stepped onto something. Whether it leaves them alone, so that nothing comes of it: a trap that is
    /// not set, or equipment that somebody else is on already.
    pub(super) fn is_harmless(&self, who: Who, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        let Some(item) = item else { return false };
        if self.is_let_to_others(who, item) {
            return true;
        }
        let use_for = |id: i32, fixture| match who {
            Who::Pet(pet) => {
                let mut pets = self.companions.iter();
                pets.find(|c| c.pet.id == pet)
                    .is_some_and(|c| c.pet.species.has_use_for(fixture, id))
            }
            _ => false,
        };
        match item.definition.kind.nature {
            // Only a pet that can swim is in the water, though others wade through it.
            Nature::Water if item.definition.kind.has_heights => {}
            Nature::Water if self.is_afraid_of_water(who) => return true,
            Nature::ForPets(PetFixture::Tree) if !matches!(who, Who::Pet(_)) => return true,
            Nature::ForPets(fixture @ (PetFixture::Toy | PetFixture::Trampoline))
                if !use_for(item.definition.id, fixture) =>
            {
                return true;
            }
            _ => {}
        }
        if matches!(item.definition.kind.conduct, Conduct::Explode) {
            return true;
        }
        match item.definition.kind.tread {
            Tread::Trap => item.state == AT_REST || !matches!(who, Who::Visitor(_)),
            Tread::Exercise => {
                let squares = self.ground.arrangement.floor_item(id);
                let squares: Vec<Position> =
                    squares.map_or_else(Vec::new, |i| i.footprint().collect());
                let mut others = self.people_on(&squares).into_iter();
                matches!(who, Who::Pet(_)) || others.any(|(other, _)| other != who)
            }
            _ => false,
        }
    }

    /// Whether somebody is a pet that cannot swim.
    fn is_afraid_of_water(&self, who: Who) -> bool {
        let Who::Pet(id) = who else { return false };
        let mut pets = self.companions.iter();
        pets.find(|c| c.pet.id == id)
            .is_some_and(|c| !c.pet.species.swims)
    }

    /// Somebody is caught in a trap, and had some effect until now.
    pub(super) fn snare(&mut self, who: Who, id: ItemId, effect: i32) {
        let Some(definition) = self.ground.arrangement.item(id).map(|i| &i.definition) else {
            return;
        };
        let known = self.settings.gear.traps.get(&definition.name).copied();
        let lasts = known.filter(|&lasts| lasts > 0).unwrap_or(HOLDS_FOR);
        let has_effect = definition.service.has_effect();
        let Who::Visitor(visit) = who else { return };
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        visitor.unit.halt();
        if has_effect {
            visitor.unit.allow_walking(false);
            self.snared.push(Snared {
                visit,
                effect,
                left: Countdown::of(super::chore::cycles(lasts)),
            });
        }
    }

    /// Lets time go by for those who are in a trap.
    pub(super) fn run_snares(&mut self, cycles: u32) {
        let mut free = Vec::new();
        self.snared.retain_mut(|snared| {
            let is_over = snared.left.pass(cycles);
            if is_over {
                free.push((snared.visit, snared.effect));
            }
            !is_over
        });
        for (visit, effect) in free {
            self.give(Who::Visitor(visit), Goods::Effect, 0, None);
            if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) {
                visitor.unit.allow_walking(true);
            }
            self.give(Who::Visitor(visit), Goods::Effect, effect, None);
        }
    }

    /// Somebody goes down a slope.
    pub(super) fn slide(&mut self, who: Who) {
        self.give(who, Goods::Effect, SNOWBOARD, None);
    }

    /// Somebody is at the end of it.
    pub(super) fn stop_sliding(&mut self, who: Who) {
        if self.effect_of(who) == SNOWBOARD {
            self.give(who, Goods::Effect, 0, None);
        }
    }

    /// Somebody gets onto a piece of equipment, and faces as it does.
    pub(super) fn work_out(&mut self, who: Who, id: ItemId) {
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let is_free = self
            .settings
            .gear
            .turns_freely
            .contains(&item.item.definition.name);
        if !is_free {
            let facing = item.rotation;
            self.hold_facing(who, Some(facing));
        }
    }

    /// Somebody gets off it again, or it goes from under them.
    pub(super) fn stop_working_out(&mut self, who: Who, id: ItemId) {
        self.give(who, Goods::Effect, 0, None);
        self.hold_facing(who, None);
        self.end_workout(id);
        self.ground.arrangement.set_state(id, AT_REST.to_owned());
        self.show_anew(id);
    }

    /// Equipment is turned, or moved from under whoever is on it, but for some who have gone along with it.
    pub(super) fn shift_equipment(&mut self, along: &[Who], was: &FloorItem, is: &FloorItem) {
        let squares: Vec<Position> = was.footprint().collect();
        for (who, _) in self.people_on(&squares) {
            if was.position == is.position {
                self.work_out(who, is.item.id);
            } else if !along.contains(&who) {
                self.stop_working_out(who, is.item.id);
            }
        }
    }

    /// Has somebody face some way and no other, or whichever they like again.
    fn hold_facing(&mut self, who: Who, facing: Option<Direction>) {
        let Some(unit) = self.unit_of_mut(who) else {
            return;
        };
        unit.allow_turning(facing.is_none());
        if let Some(facing) = facing {
            unit.turn_to(facing);
        }
    }

    /// Somebody steps onto a tile that has an effect to give. They lose it if they have it.
    pub(super) fn provide(&mut self, who: Who, id: ItemId) {
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        let effect = Values::Effect.read(&item.state).number("effectId");
        let rank = match who {
            Who::Visitor(visit) => self.visitor(visit).map(|visitor| visitor.keys.rank),
            Who::Bot(_) | Who::Pet(_) => None,
        };
        let lowest = self.settings.gear.reserved.get(&effect);
        if effect > 0
            && rank
                .zip(lowest)
                .is_some_and(|(rank, &lowest)| rank < lowest)
        {
            return;
        }
        self.show_lit(id, "1");
        self.go_out_later(id);
        let is_worn = self.effect_of(who) == effect;
        self.give(who, Goods::Effect, if is_worn { 0 } else { effect }, None);
    }

    /// Such a tile lights up, or goes out.
    pub(super) fn show_lit(&mut self, id: ItemId, lit: &str) {
        if let Some(item) = self.ground.arrangement.item(id) {
            let state = Values::Effect.read(&item.state).with("state", lit);
            self.ground.arrangement.set_state(id, state);
            self.show_anew(id);
        }
    }

    /// Somebody has walked onto something. If it is a way out and as far as they wanted to go, the hotel shows them to
    /// the room it leads to.
    pub(super) fn leave_through(&self, who: Who, id: ItemId) {
        let Some(item) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        if item.item.definition.kind.shown != Shown::Details(Details::Values(Values::Link)) {
            return;
        }
        let Who::Visitor(visit) = who else { return };
        let ends_here = self
            .visitor(visit)
            .is_some_and(|visitor| visitor.unit.goal() == item.position && !visitor.is_travelling);
        let room = Values::Link.read(&item.item.state).number("internalLink");
        if ends_here && room > 0 && !self.rides(visit) {
            self.ledger.enter(Entry::WayOut(visit, room));
        }
    }
}
