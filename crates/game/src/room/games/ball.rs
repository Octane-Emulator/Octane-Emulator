//! What rolls away from whoever runs into it.

use super::Task;
use crate::floor::{Direction, Position};
use crate::furniture::{Banzai, ItemId, Nature};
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
    by: Who,
    way: Direction,
    /// How many squares it still goes.
    left: u32,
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
    /// Somebody clicks a puck, which they hit if they are beside it.
    pub(in crate::room) fn hit(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        let is_puck =
            item.is_some_and(|item| item.definition.kind.nature == Nature::Banzai(Banzai::Puck));
        if is_puck && self.is_near(visit, id) {
            self.kick(Who::Visitor(visit), id);
        }
    }

    /// Something rolls the way somebody faces who runs into it.
    pub(super) fn kick(&mut self, by: Who, id: ItemId) {
        let Some(way) = self.unit_of(by).map(crate::walking::Unit::body) else {
            return;
        };
        let serial = self.games.next_serial();
        let roll = Roll {
            by,
            way,
            left: GOES_FOR,
            serial,
        };
        self.games.balls.insert(id, roll);
        self.timetable.plan(0, Task::Roll(id, serial));
    }

    /// Whether a ball can go to a square: people can walk there, and what is on it takes something on top.
    fn may_roll_to(&self, id: ItemId, to: Position) -> bool {
        let tile = self.ground.layout.tile(to);
        let top = self.ground.arrangement.top(to, Some(id));
        tile.is_some_and(|tile| tile.is_walkable())
            && top.is_none_or(|top| {
                let on = &top.item.definition;
                on.allows_stacking && !on.allows_sitting && !on.allows_lying
            })
    }

    /// The square a ball goes to, and the way it goes there, which is another if it has to bounce.
    fn next_square(
        &self,
        id: ItemId,
        from: Position,
        way: Direction,
    ) -> Option<(Position, Direction)> {
        let ahead = |way| {
            let to = self.ground.layout.step(from, way, 0)?;
            self.may_roll_to(id, to).then_some(to)
        };
        let mut way = way;
        for _ in 0..BOUNCES {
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
        let Some(roll) = roll.filter(|roll| roll.serial == serial) else {
            return;
        };
        let was = self.ground.arrangement.floor_item(id).cloned();
        let next = was.filter(|_| roll.left > 0).and_then(|was| {
            let (to, way) = self.next_square(id, was.position, roll.way)?;
            Some((was, to, way))
        });
        let Some((was, to, way)) = next else {
            self.games.balls.remove(&id);
            self.save(id);
            return;
        };
        if let Some(roll) = self.games.balls.get_mut(&id) {
            roll.way = way;
            roll.left -= 1;
        }

        let is_tile = |nature| nature == Nature::Banzai(Banzai::Tile);
        let there = self.ground.arrangement.at(to);
        let mut tiles = there.filter(|item| is_tile(item.item.definition.kind.nature));
        let tile = tiles.next().map(|tile| tile.item.id);
        drop(tiles);
        if let Some(tile) = tile {
            self.colour_tile(roll.by, tile);
        }

        let mut moved = was.clone();
        moved.position = to;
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
        self.timetable.plan(STEP, Task::Roll(id, serial));
    }
}
