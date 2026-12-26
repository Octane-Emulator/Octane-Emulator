//! The floor of a room with everything on it, as somebody walking sees it.

use super::arrangement::Arrangement;
use crate::floor::{Layout, Position, Tile};
use crate::walking::{Grid, Occupied, Rest, Seat, Surface};

/// A room's floor with its furniture, and people standing on it.
#[derive(Debug, Clone, Copy)]
pub struct FurnishedFloor<'a> {
    layout: &'a Layout,
    arrangement: &'a Arrangement,
    occupied: &'a Occupied,
}

impl<'a> FurnishedFloor<'a> {
    /// A floor, what is on it and who.
    #[must_use]
    pub const fn new(
        layout: &'a Layout,
        arrangement: &'a Arrangement,
        occupied: &'a Occupied,
    ) -> Self {
        Self {
            layout,
            arrangement,
            occupied,
        }
    }
}

impl Grid for FurnishedFloor<'_> {
    fn width(&self) -> u16 {
        self.layout.width()
    }

    fn length(&self) -> u16 {
        self.layout.length()
    }

    fn tile(&self, position: Position) -> Option<&Tile> {
        self.layout.tile(position)
    }

    fn is_occupied(&self, position: Position) -> bool {
        self.occupied.contains(position)
    }

    fn may_override(&self, _position: Position) -> bool {
        false
    }

    fn surface(&self, position: Position) -> Surface {
        self.layout
            .tile(position)
            .map_or(Surface::bare(0.0), |tile| self.arrangement.surface(tile))
    }

    fn seat(&self, position: Position) -> Seat {
        self.layout
            .tile(position)
            .map_or(Seat::None, |tile| self.arrangement.seat(tile))
    }

    fn bed(&self, position: Position) -> Option<Rest> {
        self.arrangement
            .bed(position, |pillow| self.occupied.contains(pillow))
    }
}
