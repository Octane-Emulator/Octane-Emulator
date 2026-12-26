//! The floor of a running room, with everything on it and everybody.

use crate::floor::{Layout, Position, Tile};
use crate::furniture::{Arrangement, FurnishedFloor, Nature};
use crate::walking::{Cover, Occupied, Rules, Search, Status, Unit};

/// How many squares in front of somebody lying down are their own bed, and no place to walk to.
const BED_LENGTH: u32 = 2;

/// What units walk on, and what finding their way takes.
///
/// A unit is no obstacle to itself, so it is lifted off the floor for as long as it is thinking or
/// stepping.
#[derive(Debug)]
pub(super) struct Ground {
    pub(super) layout: Layout,
    pub(super) arrangement: Arrangement,
    rules: Rules,
    pub(super) occupied: Occupied,
    search: Search,
}

impl Ground {
    pub(super) fn new(mut layout: Layout, arrangement: Arrangement, rules: Rules) -> Self {
        arrangement.settle_all(&mut layout);
        Self {
            rules: Rules {
                door: Some(layout.door()),
                ..rules
            },
            occupied: Occupied::for_floor(layout.width(), layout.length()),
            search: Search::new(),
            layout,
            arrangement,
        }
    }

    /// Sends a unit somewhere, and says whether it was a place to go to. Where it was not, the unit
    /// goes on where it was going.
    ///
    /// Somebody sent to a bed goes to the head of it, in the lane that was clicked or the nearest
    /// one that is free.
    pub(super) fn send(&mut self, unit: &mut Unit, to: Position) -> bool {
        let is_own_bed = unit.status(Status::Lay).is_some()
            && (0..BED_LENGTH)
                .any(|offset| self.layout.step(unit.position(), unit.body(), offset) == Some(to));
        if is_own_bed || !self.layout.holds(to) {
            return false;
        }

        self.occupied.remove(unit.position());
        let has_goal = self.set_off(unit, to);
        self.occupied.insert(unit.position());
        has_goal
    }

    fn set_off(&mut self, unit: &mut Unit, to: Position) -> bool {
        let floor = FurnishedFloor::new(&self.layout, &self.arrangement, &self.occupied);
        let goal = match self
            .arrangement
            .free_pillow(to, |pillow| self.occupied.contains(pillow))
        {
            None => to,
            Some(Some(pillow)) => pillow.position,
            Some(None) => return false,
        };
        let is_goal = self.layout.tile(goal).is_some_and(|tile| {
            // A hole in the floor passes here for a place to go to, being bare. There is no way to
            // it, so whoever is about to set off somewhere else stays where they are instead.
            let is_something_else = self.arrangement.surface(tile).cover == Cover::Other;
            tile.is_walkable() || (!is_something_else && !self.occupied.contains(goal))
        });
        if is_goal {
            unit.send_to(&mut self.search, &floor, &self.rules, goal);
        }
        is_goal
    }

    /// Has a unit set off for a square it did not choose itself, by whatever way there is.
    pub(super) fn drive(&mut self, unit: &mut Unit, to: Position) {
        self.occupied.remove(unit.position());
        let floor = FurnishedFloor::new(&self.layout, &self.arrangement, &self.occupied);
        unit.send_to(&mut self.search, &floor, &self.rules, to);
        self.occupied.insert(unit.position());
    }

    /// Puts a unit on a square without walking there, whatever is on it. Says how high it has come to
    /// stand, if the floor has such a square.
    pub(super) fn leap(&mut self, unit: &mut Unit, to: Position) -> Option<f64> {
        let height = self.layout.tile(to)?.stack_height();
        self.occupied.remove(unit.position());
        unit.leap(to, height);
        self.occupied.insert(to);
        Some(height)
    }

    /// Whether a square is dry: one does not sit down in water.
    pub(super) fn is_dry(&self, position: Position) -> bool {
        self.arrangement
            .top(position, None)
            .is_none_or(|top| top.item.definition.kind.nature != Nature::Water)
    }

    /// Whether people may walk diagonally from now on.
    pub(super) const fn allow_diagonals(&mut self, allowed: bool) {
        self.rules.diagonals = allowed;
    }

    /// One cycle of a unit. Says whether the clients have to be told of it.
    pub(super) fn step(&mut self, unit: &mut Unit) -> bool {
        self.occupied.remove(unit.position());
        let floor = FurnishedFloor::new(&self.layout, &self.arrangement, &self.occupied);
        let changed = unit.tick(&floor, &self.rules);
        self.occupied.insert(unit.position());
        changed
    }

    /// Puts a unit right after something has changed where it stands.
    pub(super) fn settle(&mut self, unit: &mut Unit) {
        let position = unit.position();
        let standing = self
            .layout
            .tile(position)
            .map_or(unit.height(), |tile| tile.stack_height());
        self.occupied.remove(position);
        let seat = self.arrangement.seat_on_top(position);
        let bed = self
            .arrangement
            .bed(position, |pillow| self.occupied.contains(pillow));
        unit.settle(seat, bed, standing);
        self.occupied.insert(unit.position());
    }

    /// Works out what some squares have become with what is on them now, and gives them back.
    pub(super) fn settle_tiles(&mut self, squares: &[Position]) -> Vec<Tile> {
        squares
            .iter()
            .filter_map(|&position| {
                let tile = self.layout.tile_mut(position)?;
                self.arrangement.settle(tile);
                Some(*tile)
            })
            .collect()
    }
}
