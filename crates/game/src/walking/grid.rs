//! The floor as somebody walking sees it: its squares, and who is in the way.

use crate::floor::{Layout, Position, Tile};

/// What walking needs to know about a room, for one unit in it. Never written to.
pub trait Grid {
    /// How many squares across.
    fn width(&self) -> u16;

    /// How many squares down.
    fn length(&self) -> u16;

    /// The square at a position, or nothing where the floor has none.
    fn tile(&self, position: Position) -> Option<&Tile>;

    /// Whether somebody other than the walker, and the pet it rides, stands there.
    fn is_occupied(&self, position: Position) -> bool;

    /// Whether the walker may enter a square whatever its state: a teleporter it is using, a gate
    /// it may open.
    fn may_override(&self, position: Position) -> bool;
}

/// An empty room: every square as its model describes it, and nobody in it.
impl Grid for Layout {
    fn width(&self) -> u16 {
        Self::width(self)
    }

    fn length(&self) -> u16 {
        Self::length(self)
    }

    fn tile(&self, position: Position) -> Option<&Tile> {
        Self::tile(self, position)
    }

    fn is_occupied(&self, _position: Position) -> bool {
        false
    }

    fn may_override(&self, _position: Position) -> bool {
        false
    }
}

/// How many people stand on each square.
///
/// A count and not a flag, because several can share a square: at the door, and anywhere in a room
/// that lets people walk through each other. One of them leaving does not make it free.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Occupied {
    width: u16,
    length: u16,
    counts: Vec<u16>,
}

impl Occupied {
    /// A floor of this size with nobody on it.
    #[must_use]
    pub fn for_floor(width: u16, length: u16) -> Self {
        Self {
            width,
            length,
            counts: vec![0; usize::from(width) * usize::from(length)],
        }
    }

    /// Says somebody came to stand here. A position off the floor is ignored.
    pub fn insert(&mut self, position: Position) {
        if let Some(count) = self.count_mut(position) {
            *count = count.saturating_add(1);
        }
    }

    /// Says somebody who stood here does no longer.
    pub fn remove(&mut self, position: Position) {
        if let Some(count) = self.count_mut(position) {
            *count = count.saturating_sub(1);
        }
    }

    /// Whether anybody stands here.
    #[must_use]
    pub fn contains(&self, position: Position) -> bool {
        node_of(position, self.width, self.length)
            .and_then(|node| self.counts.get(node))
            .is_some_and(|&count| count > 0)
    }

    fn count_mut(&mut self, position: Position) -> Option<&mut u16> {
        let node = node_of(position, self.width, self.length)?;
        self.counts.get_mut(node)
    }
}

/// A room's floor with people standing on it.
#[derive(Debug, Clone, Copy)]
pub struct Floor<'a> {
    layout: &'a Layout,
    occupied: &'a Occupied,
}

impl<'a> Floor<'a> {
    /// A floor and who is standing on it.
    #[must_use]
    pub const fn new(layout: &'a Layout, occupied: &'a Occupied) -> Self {
        Self { layout, occupied }
    }
}

impl Grid for Floor<'_> {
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
}

/// Where a position is when squares are counted row by row, if it is on the floor.
pub(super) fn node_of(position: Position, width: u16, length: u16) -> Option<usize> {
    (position.x < width && position.y < length)
        .then(|| usize::from(position.y) * usize::from(width) + usize::from(position.x))
}

/// The position a square's number stands for.
pub(super) fn position_of(node: usize, width: u16) -> Option<Position> {
    let width = usize::from(width);
    let x = u16::try_from(node.checked_rem(width)?).ok()?;
    let y = u16::try_from(node.checked_div(width)?).ok()?;

    Some(Position::new(x, y))
}
