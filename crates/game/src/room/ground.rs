//! The floor of a running room, with everybody on it.

use crate::floor::{Layout, Position};
use crate::walking::{Floor, Occupied, Rules, Search, Unit};

/// What units walk on, and what finding their way takes.
///
/// A unit is no obstacle to itself, so it is lifted off the floor for as long as it is thinking or
/// stepping.
#[derive(Debug)]
pub(super) struct Ground {
    pub(super) layout: Layout,
    rules: Rules,
    pub(super) occupied: Occupied,
    search: Search,
}

impl Ground {
    pub(super) fn new(layout: Layout, rules: Rules) -> Self {
        Self {
            rules: Rules {
                door: Some(layout.door()),
                ..rules
            },
            occupied: Occupied::for_floor(layout.width(), layout.length()),
            search: Search::new(),
            layout,
        }
    }

    /// Sends a unit somewhere. A square nobody can stand on is no destination, and leaves the unit
    /// going where it was going.
    pub(super) fn send(&mut self, unit: &mut Unit, to: Position) {
        if !self.layout.tile(to).is_some_and(|tile| tile.is_walkable()) {
            return;
        }
        self.occupied.remove(unit.position());
        let floor = Floor::new(&self.layout, &self.occupied);
        unit.send_to(&mut self.search, &floor, &self.rules, to);
        self.occupied.insert(unit.position());
    }

    /// One cycle of a unit. Says whether the clients have to be told of it.
    pub(super) fn step(&mut self, unit: &mut Unit) -> bool {
        self.occupied.remove(unit.position());
        let floor = Floor::new(&self.layout, &self.occupied);
        let changed = unit.tick(&floor, &self.rules);
        self.occupied.insert(unit.position());
        changed
    }
}
