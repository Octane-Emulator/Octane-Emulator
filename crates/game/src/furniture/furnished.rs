//! The floor of a room with everything on it, as somebody walking sees it.

use super::arrangement::Arrangement;
use super::{ItemId, Nature, PetFixture};
use crate::floor::{Layout, Position, Tile};
use crate::walking::{Grid, Occupied, Rest, Seat, Surface, Unit};

/// A room's floor with its furniture, and people standing on it.
#[derive(Debug, Clone, Copy)]
pub struct FurnishedFloor<'a> {
    layout: &'a Layout,
    arrangement: &'a Arrangement,
    occupied: &'a Occupied,
    /// Where there are bots and pets, and no people.
    figures: &'a [Position],
    /// A square whoever walks may cross though nobody else may.
    crossing: Option<Position>,
    /// Whether they can go onto fences, and if so, over their bars as well.
    goes_over: Option<bool>,
    /// Whether they can go into nests that others are in, but for those with no room.
    breeds: bool,
    full_nests: &'a [ItemId],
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
            figures: &[],
            crossing: None,
            goes_over: None,
            breeds: false,
            full_nests: &[],
        }
    }

    /// The floor with these nests on it that have no room for another.
    #[must_use]
    pub const fn with_full_nests(self, full_nests: &'a [ItemId]) -> Self {
        Self { full_nests, ..self }
    }

    fn may_nest(&self, position: Position) -> bool {
        let mut there = self.arrangement.at(position);
        there.any(|item| {
            item.item.definition.kind.nature == Nature::ForPets(PetFixture::Breeding)
                && !self.full_nests.contains(&item.item.id)
        })
    }

    /// The same, where there are bots and pets on some squares, and no people.
    #[must_use]
    pub const fn with_figures(self, figures: &'a [Position]) -> Self {
        Self { figures, ..self }
    }

    /// The floor as somebody finds it who may cross a square that nobody else may.
    #[must_use]
    pub fn crossed_by(self, unit: &Unit) -> Self {
        Self {
            crossing: unit.may_cross(),
            goes_over: unit.goes_over(),
            breeds: unit.breeds(),
            ..self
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

    fn is_rest_taken(&self, position: Position) -> bool {
        self.is_occupied(position) && !self.figures.contains(&position)
    }

    fn may_override(&self, position: Position) -> bool {
        self.crossing == Some(position)
            || self.goes_over.is_some_and(|over_bars| {
                let fence = self.arrangement.fence(position);
                fence.is_some_and(|fence| over_bars || !fence.is_bar)
            })
            || (self.breeds && self.may_nest(position))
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
