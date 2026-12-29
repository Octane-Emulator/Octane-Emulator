//! A floor plan of its own for a room: what is in the way of one, and what is taken out for it.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use super::{Room, packet};
use crate::floor::{Layout, Position, TileState};
use crate::furniture::{Arrangement, ItemId};

/// How many pieces of furniture are taken out for a plan at most.
const MOST_TAKEN: usize = 500;
/// The highest a square of a plan is taken to be when it is compared to what is there.
const HIGHEST: u32 = 26;

/// A new floor plan for a room, which is one that a room can have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redrawing {
    /// The plan as it is kept: a character a square, rows ending in a carriage return.
    pub map: String,
    /// Where the door is, in columns and rows.
    pub door: (i32, i32),
    /// Which way it is entered.
    pub direction: i32,
    /// How thick its walls are.
    pub walls: i32,
    /// How thick its floor is.
    pub floor: i32,
    /// How high its walls are, or -1 for as high as they come.
    pub height: i32,
    /// Whether furniture that is in the way goes back to its owners.
    pub takes_out: bool,
}

/// Why a room does not get a plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hindrance {
    /// There is furniture on this square.
    Taken(Position),
    /// This many pieces of furniture are in the way, which are too many to take out.
    TooMany(usize),
}

impl Hindrance {
    /// How many are not too many.
    pub const MOST: usize = MOST_TAKEN;
}

impl Redrawing {
    /// What furniture is taken out for this plan.
    ///
    /// # Errors
    ///
    /// [`Hindrance`] when furniture is in the way and is not to be taken out, or is too much.
    pub fn takes(
        &self,
        layout: &Layout,
        arrangement: &Arrangement,
    ) -> Result<Vec<ItemId>, Hindrance> {
        let mut taken = BTreeSet::new();
        let mut drawn = HashSet::new();
        let ends = self.map.trim_end_matches('\r');
        for (row, y) in ends.split('\r').zip(0_u16..) {
            for (square, x) in row.chars().zip(0_u16..) {
                let position = Position::new(x, y);
                drawn.insert(position);
                let Some(tile) = layout.tile(position) else {
                    continue;
                };
                let differs = || {
                    tile.state() != TileState::Invalid
                        && height(square) != Some(u32::from(tile.model_height()))
                };
                if is_nothing(square) || differs() {
                    self.take(position, arrangement, &mut taken)?;
                }
            }
        }
        for (position, _) in squares_taken(layout, arrangement) {
            if !drawn.contains(&position) {
                self.take(position, arrangement, &mut taken)?;
            }
        }
        if taken.len() > MOST_TAKEN {
            return Err(Hindrance::TooMany(taken.len()));
        }
        Ok(taken.into_iter().collect())
    }

    fn take(
        &self,
        position: Position,
        arrangement: &Arrangement,
        taken: &mut BTreeSet<ItemId>,
    ) -> Result<(), Hindrance> {
        let mut here = arrangement.at(position).map(|item| item.item.id).peekable();
        if !self.takes_out && here.peek().is_some() {
            return Err(Hindrance::Taken(position));
        }
        taken.extend(here);
        Ok(())
    }
}

const fn is_nothing(square: char) -> bool {
    matches!(square, 'x' | 'X')
}

/// How high a square is, by its sign in a plan.
fn height(square: char) -> Option<u32> {
    Some(square.to_digit(36)?.min(HIGHEST))
}

/// The squares of a floor with furniture on them, row by row, and how much there is on each.
#[must_use]
pub fn squares_taken(layout: &Layout, arrangement: &Arrangement) -> Vec<(Position, usize)> {
    let mut squares = BTreeMap::new();
    for position in arrangement.covered() {
        let count = arrangement.at(position).count();
        if count > 0 && layout.tile(position).is_some() {
            squares.insert((position.y, position.x), (position, count));
        }
    }
    squares.into_values().collect()
}

impl<C: Client> Room<C> {
    /// Somebody draws a new floor plan for the room. The hotel has the last word, as the room is opened anew for it.
    pub(super) fn redraw(&mut self, visit: VisitId, redrawing: Box<Redrawing>) {
        if self.visitor(visit).is_none() {
            return;
        }
        let taken = redrawing.takes(&self.ground.layout, &self.ground.arrangement);
        let entry = match taken {
            Ok(taken) => {
                if !taken.is_empty() {
                    let taken: HashSet<ItemId> = taken.into_iter().collect();
                    self.clear(0, |item| taken.contains(&item.id));
                }
                Entry::Redrawn(visit, redrawing)
            }
            Err(hindrance) => Entry::Hindered(visit, hindrance),
        };
        self.ledger.enter(entry);
    }

    /// Shows somebody on which squares there is furniture.
    pub(super) fn show_squares_taken(&mut self, visit: VisitId) {
        let squares = squares_taken(&self.ground.layout, &self.ground.arrangement);
        let squares = squares.into_iter().map(|(position, _)| position);
        let told = packet::squares_taken(&squares.collect::<Vec<_>>());
        self.tell_one(visit, told);
    }
}
