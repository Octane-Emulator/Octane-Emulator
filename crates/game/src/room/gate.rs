//! Gates that only some people may walk through.
//!
//! One is open for whoever is in the club, one for whoever is in its group, and one for whoever wears a costume.
//! Nobody finds their way around one that will not open for them: they walk up to it, and are turned away there.

use super::Room;
use super::group::Keys;
use super::packet;
use super::visitor::{Client, VisitId};
use super::wired::{Cause, Event, Who};
use crate::floor::Position;
use crate::furniture::{Arrangement, FloorItem, Gate, ItemId, Tread};
use crate::room::profile::Gender;
use crate::walking::Unit;

/// How many squares ahead somebody can get in a cycle.
const REACH: usize = 2;

/// Somebody at a gate, as far as it matters to that.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Caller<'a> {
    /// What opens for them, if they are somebody's own.
    pub(super) keys: Option<(Keys, &'a [i32])>,
    /// Which effects of furniture they have.
    pub(super) gender: Option<Gender>,
    /// The effect they wear.
    pub(super) effect: i32,
}

/// Which gate something is, if it is one.
pub(super) fn gate(item: &FloorItem) -> Option<Gate> {
    match item.item.definition.kind.tread {
        Tread::Gate(gate) => Some(gate),
        _ => None,
    }
}

impl Caller<'_> {
    /// Whether something lets them through. What is no gate does.
    pub(super) fn passes(&self, item: &FloorItem) -> bool {
        match gate(item) {
            None => true,
            Some(Gate::Club) => self.keys.is_some_and(|(keys, _)| keys.is_in_club),
            Some(Gate::Guild) => self.keys.is_some_and(|(keys, guilds)| {
                let guild = item.item.crest.as_ref().map_or(0, |crest| crest.guild);
                keys.opens_guild_gates || guilds.contains(&guild)
            }),
            Some(Gate::Costume) => item.item.definition.service.admits(self.effect),
        }
    }

    /// Tells a unit which of the next squares it will be turned away from.
    pub(super) fn look_ahead(mut self, arrangement: &Arrangement, unit: &mut Unit) {
        let from = unit.position();
        let mut barred = [None; REACH];
        if unit.is_walking() {
            let ahead: Vec<Position> = unit.path().take(REACH).collect();
            for (slot, next) in barred.iter_mut().zip(ahead) {
                let Some(top) = arrangement.top(next, None).filter(|t| gate(t).is_some()) else {
                    continue;
                };
                let left = arrangement.top(from, None);
                if left.is_some_and(|left| left.item.id == top.item.id) {
                    continue;
                }
                // What they stand on has let go of them before the gate looks at them.
                let is_worn = |left: &&FloorItem| left.item.definition.kind.tread != Tread::Costume;
                if let (Some(left), Some(gender)) = (left.filter(is_worn), self.gender)
                    && let Some(effect) =
                        super::tread::effect_after(arrangement, left.item.id, from, gender)
                {
                    self.effect = effect;
                }
                *slot = (!self.passes(top)).then_some(next);
            }
        }
        unit.bar(barred);
    }
}

impl<C: Client> Room<C> {
    pub(super) fn caller(&self, who: Who) -> Caller<'_> {
        let keys = match who {
            Who::Visitor(visit) => self
                .visitor(visit)
                .map(|visitor| (visitor.keys, visitor.profile.groups.as_slice())),
            Who::Bot(_) | Who::Pet(_) => None,
        };
        Caller {
            keys,
            gender: None,
            effect: self.effect_of(who),
        }
    }

    /// Whether somebody is in the club.
    pub(super) fn is_in_club(&self, visit: VisitId) -> bool {
        self.visitor(visit)
            .is_some_and(|visitor| visitor.keys.is_in_club)
    }

    /// Somebody is on a gate, which opens if it is for them.
    pub(super) fn open_gate(&mut self, who: Who, id: ItemId) {
        let gate = self.ground.arrangement.floor_item(id);
        if gate.is_some_and(|gate| self.caller(who).passes(gate)) {
            self.ground.arrangement.set_state(id, "1".to_owned());
            self.show_state(id);
        }
    }

    /// Shuts a gate, unless somebody is on it. Bots and pets do not count.
    pub(super) fn shut_gate(&mut self, id: ItemId) {
        let Some(at) = self
            .ground
            .arrangement
            .floor_item(id)
            .map(|gate| gate.position)
        else {
            return;
        };
        if self
            .visitors
            .iter()
            .all(|visitor| visitor.unit.position() != at)
        {
            self.ground.arrangement.set_state(id, "0".to_owned());
            self.show_anew(id);
        }
    }

    /// A gate has turned somebody away. They have stepped off what they stand on all the same, as the emulator
    /// has it.
    pub(super) fn turn_away(&mut self, who: Who, from: Position, gate_at: Position) {
        let arrangement = &self.ground.arrangement;
        let turned_away_by = arrangement.top(gate_at, None).and_then(gate);
        if let Some(left) = arrangement.top(from, None).map(|left| left.item.id) {
            self.happen(Event::new(Cause::WalkedOff, Some(who)).with(left));
            self.step_off(who, left, from);
        }
        if let (Who::Visitor(visit), Some(Gate::Club)) = (who, turned_away_by) {
            self.tell_one(visit, packet::gate_is_for_the_club());
        }
    }
}
