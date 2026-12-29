//! The floor of a running room, with everything on it and everybody.

use super::chance::Chance;
use super::pet::Couple;
use crate::floor::{Direction, Layout, Position, Tile, TileState};
use crate::furniture::{Arrangement, FurnishedFloor, ItemId, Nature};
use crate::walking::{Cover, Grid as _, Occupied, Rules, Search, Status, Unit};

/// How many squares in front of somebody lying down are their own bed, and no place to walk to.
const BED_LENGTH: u32 = 2;

/// How often somebody who may go anywhere looks for a square to go to before they let it be.
const TRIES: u32 = 10;

/// The ways to come up to somebody, the straight ones first. Of two squares as near, the first is taken.
const SIDES: [Direction; 8] = [
    Direction::South,
    Direction::North,
    Direction::East,
    Direction::West,
    Direction::NorthEast,
    Direction::NorthWest,
    Direction::SouthEast,
    Direction::SouthWest,
];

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
    /// Where there are bots and pets, and no people, when anybody last set off.
    pub(super) figures: Vec<Position>,
    search: Search,
    /// The pets that are in nests to breed.
    pub(super) couples: Vec<Couple>,
    /// The nests that have no room for another.
    pub(super) full_nests: Vec<ItemId>,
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
            figures: Vec::new(),
            search: Search::new(),
            couples: Vec::new(),
            full_nests: Vec::new(),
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
        let floor = FurnishedFloor::new(&self.layout, &self.arrangement, &self.occupied)
            .with_full_nests(&self.full_nests)
            .with_figures(&self.figures)
            .crossed_by(unit);
        let goal = match self
            .arrangement
            .free_pillow(to, |pillow| self.occupied.contains(pillow))
        {
            None => to,
            Some(Some(pillow)) => pillow.position,
            Some(None) => return false,
        };
        let is_over = unit.goes_over();
        let fence = self.arrangement.fence(goal).filter(|_| is_over.is_some());
        let is_beside_bar = fence.is_some_and(|fence| !fence.is_bar);
        let is_goal = self.layout.tile(goal).is_some_and(|tile| {
            // A hole in the floor passes here for a place to go to, being bare. There is no way to
            // it, so whoever is about to set off somewhere else stays where they are instead.
            let is_something_else = self.arrangement.surface(tile).cover == Cover::Other;
            tile.is_walkable()
                || is_beside_bar
                || (!is_something_else && !floor.is_rest_taken(goal))
        });
        if is_goal {
            unit.send_to(&mut self.search, &floor, &self.rules, goal);
        }
        is_goal
    }

    /// Has a unit set off for a square it did not choose itself, by whatever way there is.
    pub(super) fn drive(&mut self, unit: &mut Unit, to: Position) {
        self.occupied.remove(unit.position());
        let floor = FurnishedFloor::new(&self.layout, &self.arrangement, &self.occupied)
            .with_full_nests(&self.full_nests)
            .with_figures(&self.figures)
            .crossed_by(unit);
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
        Some(unit.height())
    }

    /// Some square of the floor, whether somebody is on it or not. In a room with little floor there may
    /// be none found.
    pub(super) fn square_anywhere(&self, chance: &mut Chance) -> Option<Position> {
        let mut coordinate = |limit: u16| {
            let at = chance.below(usize::from(limit));
            u16::try_from(at).unwrap_or_default()
        };
        (0..TRIES)
            .map(|_| {
                let x = coordinate(self.layout.width());
                Position::new(x, coordinate(self.layout.length()))
            })
            .find(|&at| self.layout.tile(at).is_some_and(may_go_to))
    }

    /// Some square no further than this from another, along the walls.
    pub(super) fn square_near(
        &self,
        centre: Position,
        radius: u16,
        chance: &mut Chance,
    ) -> Option<Position> {
        let near: Vec<Position> = self
            .layout
            .tiles()
            .filter(|tile| {
                let at = tile.position();
                at.x.abs_diff(centre.x) <= radius && at.y.abs_diff(centre.y) <= radius
            })
            .filter(|tile| may_go_to(tile))
            .map(|tile| tile.position())
            .collect();
        chance.pick(&near).copied()
    }

    /// The square beside another that is nearest to whoever comes from elsewhere. Nobody else is on
    /// it: it may be the one they are on already.
    pub(super) fn square_beside(&self, other: Position, from: Position) -> Option<Position> {
        self.nearest_beside(&SIDES, other, from)
    }

    /// The nearest square straight beside another where somebody can go, if there is one.
    pub(super) fn square_straight_beside(
        &self,
        other: Position,
        from: Position,
    ) -> Option<Position> {
        let straight = SIDES.split_at_checked(4)?.0;
        self.nearest_beside(straight, other, from)
    }

    /// The first square around another where somebody can go, beginning in the north.
    pub(super) fn first_beside(&self, other: Position) -> Option<Position> {
        (0..8)
            .filter_map(|turn| self.layout.step(other, Direction::from_rotation(turn), 0))
            .find(|&square| {
                let tile = self.layout.tile(square);
                let is_open = tile.is_some_and(|tile| tile.state() == TileState::Open);
                is_open && !self.occupied.contains(square)
            })
    }

    fn nearest_beside(
        &self,
        sides: &[Direction],
        other: Position,
        from: Position,
    ) -> Option<Position> {
        sides
            .iter()
            .filter_map(|&side| self.layout.step(other, side, 0))
            .filter(|&square| {
                let is_free = self.layout.tile(square).is_some_and(|t| t.is_walkable());
                is_free && (square == from || !self.occupied.contains(square))
            })
            .min_by(|&one, &other| from.distance(one).total_cmp(&from.distance(other)))
    }

    /// Whether somebody could stand on a square, for whom nobody is in the way unless people walk through one another.
    pub(super) fn is_free_to_stand(&self, tile: &Tile) -> bool {
        let is_empty = self.rules.allow_walkthrough || !self.occupied.contains(tile.position());
        tile.state() == TileState::Open && tile.is_walkable() && is_empty
    }

    /// Whether somebody can go on to a square as far as what is there now goes. Resting on it will do.
    pub(super) fn lets_onto(&self, unit: &Unit, to: Position) -> bool {
        let floor =
            FurnishedFloor::new(&self.layout, &self.arrangement, &self.occupied).crossed_by(unit);
        let is_empty = self.rules.allow_walkthrough || !self.occupied.contains(to);
        let tile = self.layout.tile(to);
        is_empty && tile.is_some_and(|tile| may_go_to(tile) || floor.may_override(to))
    }

    /// The next square along, if one can walk there.
    pub(super) fn square_in_front(&self, from: Position, facing: Direction) -> Option<Position> {
        self.layout
            .tile_in_front(from, facing)
            .filter(|tile| tile.is_walkable())
            .map(|tile| tile.position())
    }

    /// Whether a square is dry: one does not sit down in water.
    pub(super) fn is_dry(&self, position: Position) -> bool {
        self.arrangement
            .top(position, None)
            .is_none_or(|top| top.item.definition.kind.nature != Nature::Water)
    }

    /// Whether somebody may stand on a square, or sit there.
    pub(super) fn may_stand_or_sit(&self, square: Position) -> bool {
        self.layout
            .tile(square)
            .is_some_and(|tile| matches!(tile.state(), TileState::Open | TileState::Sit))
    }

    /// Whether somebody may be on a square in any way.
    pub(super) fn may_stand_or_lie(&self, square: Position) -> bool {
        self.layout.tile(square).is_some_and(may_go_to)
    }

    /// Whether people may walk diagonally from now on.
    pub(super) const fn allow_diagonals(&mut self, allowed: bool) {
        self.rules.diagonals = allowed;
    }

    /// Whether people may walk through each other, and under what is high enough, from now on.
    pub(super) const fn revise(&mut self, walkthrough: bool, underpass: bool) {
        self.rules.allow_walkthrough = walkthrough;
        self.arrangement.allow_underpass(underpass);
    }

    /// One cycle of a unit. Says whether the clients have to be told of it.
    pub(super) fn step(&mut self, unit: &mut Unit) -> bool {
        let from = unit.position();
        let has_changed = self.go_on(unit);
        if unit.position() != from {
            self.figures.retain(|&square| square != unit.position());
        }
        has_changed
    }

    /// The same for a bot or a pet.
    pub(super) fn step_figure(&mut self, unit: &mut Unit) -> bool {
        let from = unit.position();
        let has_changed = self.go_on(unit);
        let to = unit.position();
        if to != from && self.occupied.is_alone(to) {
            self.figures.push(to);
        }
        has_changed
    }

    fn go_on(&mut self, unit: &mut Unit) -> bool {
        self.occupied.remove(unit.position());
        let floor = FurnishedFloor::new(&self.layout, &self.arrangement, &self.occupied)
            .with_full_nests(&self.full_nests)
            .with_figures(&self.figures)
            .crossed_by(unit);
        let changed = unit.tick(&floor, &self.rules);
        self.occupied.insert(unit.position());
        changed
    }

    /// How many squares the last look for a way went to.
    pub(super) const fn searched(&self) -> usize {
        self.search.expanded()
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

/// Whether somebody may choose to go to a square, whether somebody is on it or not.
const fn may_go_to(tile: &Tile) -> bool {
    !matches!(tile.state(), TileState::Blocked | TileState::Invalid)
}
