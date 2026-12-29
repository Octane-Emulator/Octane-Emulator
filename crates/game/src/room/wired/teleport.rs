//! Taking people somewhere without their walking there.
//!
//! It takes its time: whoever is taken glows, is on their way a second and a half later, and glows a little
//! longer. The fast way takes half a second.

use super::Job;
use super::clock::PULSES;
use super::event::{Cause, Event, Who};
use crate::floor::{Position, TileState};
use crate::furniture::ItemId;
use crate::room::visitor::Client;
use crate::room::{Room, packet};
use crate::walking::{Status, Unit};

/// How far below its stack height a seat is sat on.
pub(super) const SEAT_DEPTH: f64 = 0.5;

/// How a way of being taken somewhere goes.
struct Course {
    /// The effect whoever is taken glows with.
    glow: i32,
    /// How many pulses after the next cycle begins they are told to be standing still.
    halt: u64,
    /// How many until they are there.
    land: u64,
    /// How many until they glow no more.
    fade: u64,
}

const USUAL: Course = Course {
    glow: GLOW,
    halt: 2 * PULSES,
    land: 3 * PULSES,
    fade: 6 * PULSES,
};

const FAST: Course = Course {
    glow: 235,
    halt: 0,
    land: PULSES,
    fade: 2 * PULSES,
};

/// The effect of a teleport.
pub(super) const GLOW: i32 = 4;

/// Somebody who is being taken somewhere, or has been a moment ago.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Traveller {
    /// Whether they are about to land, and are taken nowhere else until they have.
    is_bound: bool,
    /// The pulse they glow until.
    glows_until: u64,
    /// The gate they have gone through ahead of getting to it, and where that is.
    gate: Option<(ItemId, Position)>,
}

impl<C: Client> Room<C> {
    /// Takes people to furniture. Each is taken to one piece, and nobody to one that somebody else is taken
    /// to until all have been used.
    pub(super) fn take_away(&mut self, people: &[Who], furniture: &[ItemId], is_fast: bool) {
        let mut round = Vec::new();
        for &who in people {
            if round.is_empty() {
                round = furniture.to_vec();
                self.chance.shuffle(&mut round);
            }
            let Some(item) = round.pop() else {
                return;
            };
            let to = self.ground.arrangement.floor_item(item);
            if let Some(to) = to.map(|item| item.position) {
                self.send_off(who, to, is_fast);
            }
        }
    }

    pub(super) fn send_off(&mut self, who: Who, to: Position, is_fast: bool) {
        let traveller = self.wired.travellers.get(&who);
        let is_bound = traveller.is_some_and(|traveller| traveller.is_bound);
        if is_bound || self.unit_of(who).is_none() {
            return;
        }
        self.wake(who);

        let course = if is_fast { FAST } else { USUAL };
        let start = self.wired.clock.next_cycle();
        self.glow(who, course.glow, start + course.fade);
        if is_fast && let Some(unit) = self.unit_of_mut(who) {
            unit.stay();
        }
        let land = start + course.land;
        let to = self.landing(to);
        let halt = start + course.halt;
        self.wired.plan(halt, Job::Halt(who));
        if !is_fast {
            self.wired.plan(halt, Job::WalkAhead(who, to));
        }
        // What comes of their being as good as there may still have them taken somewhere else.
        self.wired.plan(land - PULSES, Job::Bind(who));
        self.wired.plan(land, Job::Land(who, to, is_fast));
    }

    /// Has somebody glow until some pulse, unless they do already.
    pub(super) fn glow(&mut self, who: Who, effect: i32, until: u64) {
        let now = self.wired.clock.now();
        let Some(unit) = self.unit_of(who).map(Unit::id) else {
            return;
        };
        let traveller = self.wired.travellers.entry(who).or_default();
        if traveller.glows_until <= now {
            traveller.glows_until = until;
            self.wired.plan(until, Job::Fade(who));
            self.tell(packet::effect(unit, effect));
        }
    }

    /// Somebody is about to land.
    pub(super) fn bind(&mut self, who: Who) {
        self.wired.travellers.entry(who).or_default().is_bound = true;
    }

    /// Somebody glows no more, and wears again what they wore.
    pub(super) fn fade(&mut self, who: Who) {
        let traveller = self.wired.travellers.get(&who);
        if !traveller.is_some_and(|traveller| traveller.is_bound) {
            self.wired.travellers.remove(&who);
        }
        if let Some(unit) = self.unit_of(who).map(Unit::id) {
            let worn = self.bearing_of(who).effect();
            self.tell(packet::effect(unit, worn));
        }
    }

    /// Somebody is about to be gone. What they are taken to counts as walked onto from then on, if they are
    /// not on it already.
    pub(super) fn walk_ahead(&mut self, who: Who, to: Position) {
        let Some(from) = self.unit_of(who).map(Unit::position) else {
            return;
        };
        let arrangement = &self.ground.arrangement;
        let number = |at| arrangement.top(at, None).map(|item| item.item.id);
        if let Some(item) = number(to).filter(|_| from != to)
            && Some(item) != number(from)
        {
            if self.is_team_gate(item) {
                self.change_footing(who, from, None, Some(item));
                self.wired.travellers.entry(who).or_default().gate = Some((item, to));
            }
            self.happen(Event::new(Cause::WalkedOn, Some(who)).with(item));
            self.notice_entry(who, item);
        }
    }

    /// Puts somebody where they have been taken. If they walk onto what is there only now, they do so even
    /// if they were on it before.
    pub(super) fn land(&mut self, who: Who, to: Position, walks_on: bool) {
        let traveller = self.wired.travellers.get_mut(&who);
        let passed = traveller.and_then(|traveller| {
            traveller.is_bound = false;
            let gate = &mut traveller.gate;
            gate.take_if(|(_, at)| !walks_on && *at == to)
        });
        if self.is_stepping_out(who) {
            return;
        }
        let Some(from) = self.unit_of(who).map(Unit::position) else {
            return;
        };
        self.thaw_elsewhere(who);
        if let Some(left) = self.ground.arrangement.top(from, None) {
            let left = left.item.id;
            self.happen(Event::new(Cause::WalkedOff, Some(who)).with(left));
        }
        let Some(height) = self.ground.layout.tile(to).map(|tile| tile.stack_height()) else {
            return;
        };
        let is_seat = self.ground.arrangement.seat_on_top(to).is_some();
        let height = if is_seat { height - SEAT_DEPTH } else { height };
        let Some(unit) = self.unit_of_mut(who) else {
            return;
        };
        unit.clear_status(Status::Move);
        unit.place(to, height);
        self.ground.occupied.remove(from);
        self.ground.occupied.insert(to);
        self.free_to_walk(who);
        self.settle_people(&[to]);
        // Whoever comes to lie in a bed there may be put on another square of it.
        let is_there = self.unit_of(who).map(Unit::position) == Some(to);
        let there = self.ground.arrangement.top(to, None);
        let there = there.filter(|_| is_there);
        let there = there.map(|item| item.item.id);
        let is_gate = there.is_some_and(|item| self.is_team_gate(item));
        if is_gate {
            let passed = passed.map(|(gate, _)| gate);
            self.pass_or_have_passed(who, (from, to), passed);
        }
        if let Some(item) = there.filter(|_| walks_on) {
            self.happen(Event::new(Cause::WalkedOn, Some(who)).with(item));
            self.notice_entry(who, item);
        }
        if !is_gate {
            self.tread(who, from, to);
        }
        self.bring_horses_at_once();
    }

    /// Somebody lands on a gate. They go through it, even if they were on it before, unless they did ahead of that.
    fn pass_or_have_passed(
        &mut self,
        who: Who,
        (from, to): (Position, Position),
        passed: Option<ItemId>,
    ) {
        let number = |at| Some(self.ground.arrangement.top(at, None)?.item.id);
        let (left, entered) = (number(from), number(to));
        let left = left.filter(|_| left != entered);
        self.change_footing(who, from, left, entered.filter(|_| passed != entered));
    }

    /// The square somebody gets to who is taken to another: that, or one beside it if there is no standing
    /// there.
    fn landing(&self, to: Position) -> Position {
        let is_open = |at: &Position| {
            let tile = self.ground.layout.tile(*at);
            tile.is_some_and(|tile| {
                !matches!(tile.state(), TileState::Blocked | TileState::Invalid)
            })
        };
        let beside = (0..8).filter_map(|rotation| {
            let side = crate::floor::Direction::from_rotation(rotation);
            self.ground.layout.step(to, side, 0)
        });
        std::iter::once(to)
            .chain(beside)
            .find(is_open)
            .unwrap_or(to)
    }
}
