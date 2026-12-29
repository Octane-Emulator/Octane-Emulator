//! Gates that let people through one way.
//!
//! Nobody can walk through one. Whoever stands before it may ask to be let through: it opens for them alone,
//! they step into it, and are sent on to the other side.

use super::Room;
use super::visitor::{Client, VisitId, Visitor};
use super::wired::{Cause, Event, Who};
use crate::floor::{Direction, Position};
use crate::furniture::{Conduct, ItemId, packet};
use crate::walking::Status;

/// Somebody on their way through a gate.
#[derive(Debug)]
pub(super) struct Passage {
    pub(super) gate: ItemId,
    at: Position,
    visit: VisitId,
    /// Where they are on their way to: the other side, or `None` as long as they are not in the gate.
    beyond: Option<Position>,
}

/// The way through a gate that faces some way.
fn across(facing: Direction) -> Direction {
    Direction::from_rotation(i32::from(facing.rotation()) + 4)
}

impl<C: Client> Room<C> {
    /// Somebody wants to be let through a gate. One with no way out behind it stays shut.
    pub(super) fn pass_through(&mut self, visit: VisitId, id: ItemId) {
        let gate = self.ground.arrangement.floor_item(id);
        let is_gate =
            gate.is_some_and(|gate| gate.item.definition.kind.conduct == Conduct::LetThrough);
        let is_shut = !self.passages.iter().any(|passage| passage.gate == id);
        let is_travelling = |visitor: &Visitor<C>| visitor.is_travelling;
        if !is_gate || !is_shut || self.visitor(visit).is_none_or(is_travelling) {
            return;
        }
        // Boxes hear of whoever asks, wherever they are, and may do something about the gate.
        self.notice_use(visit, id);
        let Some(gate) = self.ground.arrangement.floor_item(id) else {
            return;
        };
        let at = gate.position;
        let before = self.ground.layout.step(at, gate.rotation, 0);
        let beyond = self.ground.layout.step(at, across(gate.rotation), 0);
        let is_free = !self.ground.occupied.contains(at)
            && !self
                .passages
                .iter()
                .any(|p| p.gate == id || p.visit == visit);
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == visit) else {
            return;
        };
        let may_go = visitor.unit.may_walk()
            && visitor.view.may_walk()
            && visitor.cycles_to_go.is_none()
            && !visitor.is_travelling;
        let has_way_out = beyond.is_some_and(|beyond| self.ground.lets_onto(&visitor.unit, beyond));
        if !is_free || !may_go || !has_way_out || before != Some(visitor.unit.position()) {
            return;
        }
        visitor.unit.look_at(at);
        visitor.unit.let_across(Some(at));
        self.ground.drive(&mut visitor.unit, at);
        self.passages.push(Passage {
            gate: id,
            at,
            visit,
            beyond: None,
        });
        self.tell(packet::item_state_number(id, 1));
    }

    /// Whether somebody is on their way through a gate. They do not leave by the door then.
    pub(super) fn is_passing(passages: &[Passage], visit: VisitId) -> bool {
        passages.iter().any(|passage| passage.visit == visit)
    }

    /// Sends those on who are in a gate, and shuts the gates nobody is in any more.
    pub(super) fn run_passages(&mut self) {
        let mut open = Vec::new();
        for mut passage in std::mem::take(&mut self.passages) {
            if self.goes_on(&mut passage) {
                open.push(passage);
            } else {
                self.shut(&passage);
            }
        }
        self.passages.extend(open);
    }

    fn goes_on(&mut self, passage: &mut Passage) -> bool {
        let gate = self.ground.arrangement.floor_item(passage.gate);
        let Some(facing) = gate.map(|gate| gate.rotation) else {
            return false;
        };
        let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == passage.visit) else {
            return false;
        };
        let unit = &mut visitor.unit;
        let is_inside = unit.position() == passage.at;
        let is_moving = unit.path().next().is_some() || unit.status(Status::Move).is_some();
        match passage.beyond {
            None if is_inside => {
                let beyond = self.ground.layout.step(passage.at, across(facing), 0);
                let Some(beyond) = beyond else {
                    return false;
                };
                unit.let_across(None);
                self.ground.drive(unit, beyond);
                let goes = unit.goal() == beyond;
                passage.beyond = Some(beyond);
                let who = Some(Who::Visitor(passage.visit));
                self.happen(Event::new(Cause::WalkedOn, who).with(passage.gate));
                goes
            }
            None => unit.goal() == passage.at && is_moving,
            Some(beyond) => is_inside && unit.goal() == beyond && is_moving,
        }
    }

    /// Shuts a gate that is gone from where it was, if somebody was on their way through it.
    pub(super) fn close_passage(&mut self, gate: ItemId) {
        while let Some(index) = self.passages.iter().position(|p| p.gate == gate) {
            let passage = self.passages.remove(index);
            self.shut(&passage);
        }
    }

    fn shut(&mut self, passage: &Passage) {
        if let Some(visitor) = self.visitors.iter_mut().find(|v| v.visit == passage.visit) {
            visitor.unit.let_across(None);
        }
        self.tell(packet::item_state_number(passage.gate, 0));
    }
}
