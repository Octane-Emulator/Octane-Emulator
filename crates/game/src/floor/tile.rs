//! One square of a room's floor.

use super::height;

/// Where a square is on a room's floor.
///
/// Equality is position and nothing else, which is why height does not live here: the reference
/// implementation's tile compares equal on its coordinates alone, so two tiles at different heights
/// count as the same key in a map. Keeping the key separate from the tile makes that correct rather
/// than surprising.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Position {
    /// How far across.
    pub x: u16,
    /// How far down.
    pub y: u16,
}

impl Position {
    /// A position at these coordinates.
    #[must_use]
    pub const fn new(x: u16, y: u16) -> Self {
        Self { x, y }
    }

    /// How far away another position is, as the crow flies.
    #[must_use]
    pub fn distance(self, other: Self) -> f64 {
        let x = f64::from(self.x) - f64::from(other.x);
        let y = f64::from(self.y) - f64::from(other.y);
        x.hypot(y)
    }

    /// Whether another position is no further away than this many squares, as the crow flies.
    #[must_use]
    pub fn is_within(self, other: Self, squares: u32) -> bool {
        let square = |distance: u64| distance * distance;
        let (x, y) = (self.x.abs_diff(other.x), self.y.abs_diff(other.y));
        square(x.into()) + square(y.into()) <= square(squares.into())
    }

    /// Whether two positions touch, corners included. A position touches itself.
    #[must_use]
    pub fn is_adjacent(self, other: Self) -> bool {
        self.x.abs_diff(other.x) <= 1 && self.y.abs_diff(other.y) <= 1
    }
}

/// What a square of floor is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TileState {
    /// Can be walked on.
    Open,
    /// Has something on it that cannot be walked through.
    Blocked,
    /// Is not floor at all.
    Invalid,
    /// Can be sat on.
    Sit,
    /// Can be lain on.
    Lay,
}

/// The sentinel the reference implementation puts in a stack height it will not accept.
const REFUSED_STACK_HEIGHT: f64 = 32767.0;

/// One square of a room's floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    position: Position,
    model_height: u8,
    stack_height: f64,
    state: TileState,
    allows_stacking: bool,
}

/// What clients are told of how high things stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tells {
    /// How high something would sit, and where nothing may be put.
    #[default]
    Stacks,
    /// Only the floor, as if nothing stood on it and everything went anywhere.
    Floor,
}

impl Tells {
    /// What they are told of a square.
    #[must_use]
    pub fn of(self, tile: Tile) -> i16 {
        match self {
            Self::Stacks => tile.height_code(),
            Self::Floor => tile.floor_code(),
        }
    }
}

impl Tile {
    /// A tile as the room's model describes it, with nothing on it yet.
    #[must_use]
    pub fn new(position: Position, model_height: u8, state: TileState) -> Self {
        Self {
            position,
            model_height,
            stack_height: f64::from(model_height),
            state,
            allows_stacking: state != TileState::Invalid,
        }
    }

    /// Where it is.
    #[must_use]
    pub const fn position(self) -> Position {
        self.position
    }

    /// How high the floor itself is here, as the room's model says.
    #[must_use]
    pub const fn model_height(self) -> u8 {
        self.model_height
    }

    /// How high something placed here would sit: the floor, plus whatever is stacked on it.
    #[must_use]
    pub const fn stack_height(self) -> f64 {
        self.stack_height
    }

    /// What this square is.
    #[must_use]
    pub const fn state(self) -> TileState {
        self.state
    }

    /// Whether a unit can walk here.
    #[must_use]
    pub fn is_walkable(self) -> bool {
        self.state == TileState::Open
    }

    /// Whether anything more may be stacked here.
    #[must_use]
    pub fn allows_stacking(self) -> bool {
        self.state != TileState::Invalid && self.allows_stacking
    }

    /// Sets what this square is.
    pub fn set_state(&mut self, state: TileState) {
        self.state = state;
    }

    /// Says a square may take no more. Its height is then that of its floor.
    pub fn refuse_stacking(&mut self) {
        self.allows_stacking = false;
        self.stack_height = f64::from(self.model_height);
    }

    /// Sets how high something placed here would sit.
    ///
    /// A square that is not floor keeps the reference implementation's sentinel height and takes
    /// nothing. A height below zero, or the sentinel itself, is refused and the square falls back to
    /// its own floor.
    pub fn set_stack_height(&mut self, stack_height: f64) {
        if self.state == TileState::Invalid {
            self.stack_height = REFUSED_STACK_HEIGHT;
            self.allows_stacking = false;
            return;
        }

        if stack_height >= 0.0 && (stack_height - REFUSED_STACK_HEIGHT).abs() > f64::EPSILON {
            self.stack_height = stack_height;
            self.allows_stacking = true;
        } else {
            self.allows_stacking = false;
            self.stack_height = f64::from(self.model_height);
        }
    }

    /// This square as one entry of the height map the client reads.
    #[must_use]
    pub fn height_code(self) -> i16 {
        if self.state == TileState::Invalid {
            return height::NO_TILE;
        }

        if self.allows_stacking() {
            height::encode(self.stack_height, false)
        } else {
            height::encode(0.0, true)
        }
    }

    /// The same for a hotel whose clients are only told of the floor, whatever stands on it.
    #[must_use]
    pub fn floor_code(self) -> i16 {
        height::encode(f64::from(self.model_height), false)
    }
}
