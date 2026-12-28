//! What rolls away from whoever runs into it: the puck of Battle Banzai, and a football.
//!
//! What goes for a football only is in [`football`](super::football). There is another that rolls in its own way, in
//! [`dribble`](super::dribble).

use super::Task;
use crate::floor::{Direction, Position};
use crate::furniture::{Banzai, Football, ItemId, Nature};
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::Who;
use crate::room::{Room, packet as room_packet};

/// How many squares a puck goes when it is hit, and how long it takes for each, in thousandths of a second.
const GOES_FOR: u32 = 5;
const STEP: u64 = 150;

/// How often something may bounce before it has gone anywhere. It lies still then, for it has nowhere to go.
const BOUNCES: u32 = 4;

/// Something that rolls.
#[derive(Debug, Clone, Copy)]
pub(super) struct Roll {
    /// Who has hit it.
    pub(super) by: Who,
    pub(super) way: Direction,
    /// How many squares it has gone, and how many it goes in all.
    pub(super) gone: u32,
    pub(super) goes: u32,
    /// Whether it is pushed along by somebody who walks through it. It does not bounce then.
    pub(super) is_pushed: bool,
    /// What tells it from how it rolled before it was hit again.
    serial: u64,
}

/// The ways something goes that comes slanting at a wall: as off one to its side, and as off one ahead.
const fn slants(way: Direction) -> Option<[Direction; 2]> {
    Some(match way {
        Direction::NorthEast => [Direction::NorthWest, Direction::SouthEast],
        Direction::SouthEast => [Direction::SouthWest, Direction::NorthEast],
        Direction::SouthWest => [Direction::SouthEast, Direction::NorthWest],
        Direction::NorthWest => [Direction::NorthEast, Direction::SouthWest],
        Direction::North | Direction::East | Direction::South | Direction::West => return None,
    })
}

impl<C: Client> Room<C> {
    /// Somebody clicks something that rolls, which they hit if they are beside it.
    pub(in crate::room) fn hit(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        let nature = item.map(|item| item.definition.kind.nature);
        if !self.is_near(visit, id) {
            return;
        }
        let who = Who::Visitor(visit);
        match nature {
            Some(Nature::Banzai(Banzai::Puck)) => self.kick(who, id),
            Some(Nature::Football(Football::Ball)) => self.tackle(who, id),
            Some(Nature::Football(Football::Dribbled)) => self.shoot(who, id),
            _ => {}
        }
    }

    /// Whether something that is kicked still rolls.
    pub(in crate::room) fn is_rolling(&self, id: ItemId) -> bool {
        self.games.balls.contains_key(&id)
    }

    /// The way somebody faces.
    pub(super) fn way_of(&self, who: Who) -> Option<Direction> {
        self.unit_of(who).map(crate::walking::Unit::body)
    }

    /// A puck rolls the way somebody faces who runs into it.
    pub(super) fn kick(&mut self, by: Who, id: ItemId) {
        if let Some(way) = self.way_of(by) {
            self.set_rolling(id, (by, way), GOES_FOR, false);
        }
    }

    /// Something begins to roll, however it rolled before.
    pub(super) fn set_rolling(
        &mut self,
        id: ItemId,
        (by, way): (Who, Direction),
        goes: u32,
        is_pushed: bool,
    ) {
        let serial = self.games.next_serial();
        let roll = Roll {
            by,
            way,
            gone: 0,
            goes,
            is_pushed,
            serial,
        };
        self.games.balls.insert(id, roll);
        self.timetable.plan(0, Task::Roll(id, serial));
    }

    fn is_football(&self, id: ItemId) -> bool {
        let item = self.ground.arrangement.item(id);
        item.is_some_and(|item| item.definition.kind.nature == Nature::Football(Football::Ball))
    }

    /// Whether a puck can go to a square: people can walk there, and what is on it takes something on top.
    fn may_slide_to(&self, id: ItemId, to: Position) -> bool {
        let tile = self.ground.layout.tile(to);
        let top = self.ground.arrangement.top(to, Some(id));
        tile.is_some_and(|tile| tile.is_walkable())
            && top.is_none_or(|top| {
                let on = &top.item.definition;
                on.allows_stacking && !on.allows_sitting && !on.allows_lying
            })
    }

    /// The square something goes to, and the way it goes there, which is another if it has to bounce.
    fn next_square(&self, id: ItemId, from: Position, roll: Roll) -> Option<(Position, Direction)> {
        let is_football = self.is_football(id);
        let ahead = |way| {
            let to = self.ground.layout.step(from, way, 0)?;
            let may = if is_football {
                self.may_fly_to(id, from, to)
            } else {
                self.may_slide_to(id, to)
            };
            may.then_some(to)
        };
        let mut way = roll.way;
        let bounces = if roll.is_pushed { 1 } else { BOUNCES };
        for _ in 0..bounces {
            if let Some(to) = ahead(way) {
                return Some((to, way));
            }
            let slants = slants(way).into_iter().flatten();
            let slant = slants.into_iter().find(|&way| ahead(way).is_some());
            way = slant.unwrap_or(way.opposite());
        }
        None
    }

    /// A ball rolls on to the next square, or comes to lie still.
    pub(super) fn roll_on(&mut self, id: ItemId, serial: u64) {
        let roll = self.games.balls.get(&id).copied();
        let Some(mut roll) = roll.filter(|roll| roll.serial == serial) else {
            return;
        };
        let is_football = self.is_football(id);
        let from = self.ground.arrangement.floor_item(id);
        let from = from.map(|item| item.position);
        let next = from.filter(|_| roll.gone < roll.goes).and_then(|from| {
            let (to, way) = self.next_square(id, from, roll)?;
            Some((from, to, way))
        });
        roll.gone += 1;
        let next =
            next.filter(|&(from, to, _)| !is_football || !self.is_caught(id, from, to, roll));
        let Some((from, to, way)) = next else {
            self.games.balls.remove(&id);
            if is_football {
                self.come_to_lie(id);
            }
            self.save(id);
            return;
        };
        roll.way = way;
        self.games.balls.insert(id, roll);
        let wait = if is_football {
            self.fly_on(id, from, to, roll)
        } else {
            self.colour_under_puck(roll.by, to);
            STEP
        };
        self.carry_ball(id, to, None);
        self.timetable.plan(wait, Task::Roll(id, serial));
    }

    fn colour_under_puck(&mut self, by: Who, to: Position) {
        let is_tile = |nature| nature == Nature::Banzai(Banzai::Tile);
        let mut there = self.ground.arrangement.at(to);
        let tile = there.find(|item| is_tile(item.item.definition.kind.nature));
        let tile = tile.map(|tile| tile.item.id);
        drop(there);
        if let Some(tile) = tile {
            self.colour_tile(by, tile);
        }
    }

    /// Has a ball be on another square, facing this way if it is to turn.
    pub(super) fn carry_ball(&mut self, id: ItemId, to: Position, turned: Option<Direction>) {
        let Some(was) = self.ground.arrangement.floor_item(id).cloned() else {
            return;
        };
        let mut moved = was.clone();
        moved.position = to;
        moved.rotation = turned.unwrap_or(was.rotation);
        let height = self.ground.layout.tile(to).map(|tile| tile.stack_height());
        moved.z = height.unwrap_or(was.z);
        self.ground.arrangement.put(moved.clone());
        self.tell(room_packet::rolled(
            id,
            (was.position, was.z),
            (to, moved.z),
            None,
        ));
        let mut squares: Vec<Position> = was.footprint().chain(moved.footprint()).collect();
        squares.sort_unstable();
        squares.dedup();
        self.notice_moved_away(&was, to);
        self.moved_from_under(&was, &moved);
        self.tell_heights(&squares);
    }
}
