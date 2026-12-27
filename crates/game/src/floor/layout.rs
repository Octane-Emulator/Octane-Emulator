//! A room's floor, read from the model its hotel stores.
//!
//! The model is a string of rows: one character per square, rows separated by a carriage return.
//! A digit is that height, a letter is ten plus its place in the alphabet, `x` is not floor, and a
//! blank is height zero. The reference implementation's reading of it has several quirks that this
//! keeps, because sixty models ship with the reference implementation and real hotels have built
//! more on top of them; each is named where it is kept.

use super::direction::Direction;
use super::tile::{Position, Tile, TileState};

/// The most squares a model may have along one side.
///
/// The reference implementation has no limit, and a model is hotel data rather than anything a
/// player sends, so this is not a defence against an attack. It is a defence against a typo: the
/// largest model that ships is 69 by 10, the longest 29 by 68, and the biggest 2,500 squares in
/// all, so nothing real comes close — while a row length with an extra digit in it would otherwise
/// ask for an allocation measured in gigabytes.
pub const MAX_SIDE: usize = 256;

/// Why a model could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    /// The model has no squares in it.
    ///
    /// The reference implementation builds a floor of no tiles here and carries on, which leaves a
    /// room nobody can enter and nothing saying why. Refusing it says so.
    #[error("the model describes no floor at all")]
    Empty,
    /// The model is larger than [`MAX_SIDE`] along one side.
    #[error("the model is {width} by {length} squares, more than the {MAX_SIDE} a side allowed")]
    TooLarge {
        /// How many squares across.
        width: usize,
        /// How many squares down.
        length: usize,
    },
    /// The model has no square anybody could stand on, and its door is outside it.
    ///
    /// The reference implementation leaves such a room without a door tile at all, and every entry
    /// then has nowhere to arrive.
    #[error("the model's door is outside it and it has no open square to use instead")]
    NoDoor,
}

/// A room's floor.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    width: u16,
    length: u16,
    tiles: Vec<Tile>,
    door: Position,
    door_height: u8,
    door_direction: Direction,
    map: String,
}

impl Layout {
    /// Reads a model.
    ///
    /// # Errors
    ///
    /// [`LayoutError`] where the model does not describe a floor a room could use.
    pub fn parse(
        model: &str,
        door_x: i32,
        door_y: i32,
        door_direction: i32,
    ) -> Result<Self, LayoutError> {
        let rows = split_rows(model);
        let (Some(first), true) = (rows.first(), !rows.is_empty()) else {
            return Err(LayoutError::Empty);
        };

        let width = first.chars().count();
        let length = rows.len();
        if width == 0 {
            return Err(LayoutError::Empty);
        }
        if width > MAX_SIDE || length > MAX_SIDE {
            return Err(LayoutError::TooLarge { width, length });
        }

        let mut tiles = Vec::with_capacity(width * length);

        for (y, row) in rows.iter().enumerate() {
            // A row of the wrong length cannot be read square by square, so the whole row is
            // nothing. The reference implementation left such squares empty and told callers they
            // existed, which is how it came to dereference nothing; one model it ships, `the_den`,
            // has a row of twenty where the rest are sixteen, and bytes below a space in it.
            let readable = row.chars().count() == width;

            for x in 0..width {
                let position = position_at(x, y);

                if !readable {
                    tiles.push(Tile::new(position, 0, TileState::Invalid));
                    continue;
                }

                let square = row.chars().nth(x).unwrap_or(' ');
                let (state, model_height) = read_square(square);
                tiles.push(Tile::new(position, model_height, state));
            }
        }

        let mut layout = Self {
            width: truncate(width),
            length: truncate(length),
            tiles,
            door: Position::new(0, 0),
            door_height: 0,
            door_direction: Direction::from_rotation(door_direction),
            // The model as the client is given it, which it reads for itself.
            map: model.replace("\r\n", "\r"),
        };

        layout.settle_door(door_x, door_y)?;
        Ok(layout)
    }

    /// Works out where the door is and how high it sits.
    ///
    /// A door inside the model is taken as it stands, whatever its square is. One outside it — a
    /// model somebody edited by hand — falls back to the first square that is floor, read row by
    /// row, and takes that square's height.
    ///
    /// Either way the door takes nothing stacked on it, and then it takes the height of the square
    /// in front of it: that is what makes a door in a wall stand level with the room rather than
    /// with the wall, and what opens it when the two differ.
    fn settle_door(&mut self, door_x: i32, door_y: i32) -> Result<(), LayoutError> {
        let inside = (0..i32::from(self.width)).contains(&door_x)
            && (0..i32::from(self.length)).contains(&door_y);

        self.door = if inside {
            Position::new(truncate_i32(door_x), truncate_i32(door_y))
        } else {
            let first = self
                .tiles
                .iter()
                .find(|tile| tile.state() != TileState::Invalid)
                .ok_or(LayoutError::NoDoor)?;
            self.door_height = first.model_height();
            first.position()
        };

        let door = self.door;
        let Some(tile) = self.tile_mut(door) else {
            return Err(LayoutError::NoDoor);
        };
        tile.refuse_stacking();
        let door_state = tile.state();

        let Some(front) = self.tile_in_front(door, self.door_direction) else {
            return Ok(());
        };
        if front.state() == TileState::Invalid {
            return Ok(());
        }

        if self.door_height != front.model_height() || door_state != front.state() {
            self.door_height = front.model_height();
            if let Some(tile) = self.tile_mut(door) {
                tile.set_state(TileState::Open);
            }
        }

        Ok(())
    }

    /// How many squares across.
    #[must_use]
    pub const fn width(&self) -> u16 {
        self.width
    }

    /// How many squares down.
    #[must_use]
    pub const fn length(&self) -> u16 {
        self.length
    }

    /// The model as the client reads it: a character a square, rows ending in a carriage return.
    #[must_use]
    pub fn map(&self) -> &str {
        &self.map
    }

    /// Where a unit entering the room arrives.
    #[must_use]
    pub const fn door(&self) -> Position {
        self.door
    }

    /// How high the door sits.
    #[must_use]
    pub const fn door_height(&self) -> u8 {
        self.door_height
    }

    /// Which way the door faces.
    #[must_use]
    pub const fn door_direction(&self) -> Direction {
        self.door_direction
    }

    /// Whether a position is inside the floor.
    #[must_use]
    pub const fn holds(&self, position: Position) -> bool {
        position.x < self.width && position.y < self.length
    }

    /// The square at a position, if the floor has one.
    #[must_use]
    pub fn tile(&self, position: Position) -> Option<&Tile> {
        self.tiles.get(self.index(position)?)
    }

    /// The square at a position, to be changed.
    pub fn tile_mut(&mut self, position: Position) -> Option<&mut Tile> {
        let index = self.index(position)?;
        self.tiles.get_mut(index)
    }

    /// Every square, row by row.
    pub fn tiles(&self) -> impl Iterator<Item = &Tile> {
        self.tiles.iter()
    }

    /// The square a given number of steps from another in some direction, if the floor has one.
    #[must_use]
    pub fn tile_in_front(&self, from: Position, direction: Direction) -> Option<&Tile> {
        self.tile(self.step(from, direction, 0)?)
    }

    /// Whether a square leads up to one beside it, corners included, that is one higher.
    pub(crate) fn is_step(&self, position: Position) -> bool {
        self.tile(position).is_some_and(|tile| {
            let around = (0..8).map(Direction::from_rotation);
            around
                .filter_map(|side| self.tile_in_front(position, side))
                .any(|beside| beside.model_height() == tile.model_height().saturating_add(1))
        })
    }

    /// How high the floor itself is in the middle of a square: half as high again as the square where it is a step.
    pub(crate) fn altitude(&self, position: Position) -> f64 {
        let height = self
            .tile(position)
            .map_or(0.0, |tile| f64::from(tile.model_height()));
        if self.is_step(position) {
            height + 0.5
        } else {
            height
        }
    }

    /// Where a number of steps in a direction lands, if it lands on the floor.
    ///
    /// `offset` is how many squares to skip, so zero is the next square along.
    #[must_use]
    pub fn step(&self, from: Position, direction: Direction, offset: u32) -> Option<Position> {
        let (dx, dy) = direction.offset();
        let steps = i64::from(offset) + 1;
        let x = i64::from(from.x) + i64::from(dx) * steps;
        let y = i64::from(from.y) + i64::from(dy) * steps;

        if x < 0 || y < 0 || x >= i64::from(self.width) || y >= i64::from(self.length) {
            return None;
        }

        Some(Position::new(truncate_i64(x), truncate_i64(y)))
    }

    /// Where a position sits in the row-by-row list of squares.
    fn index(&self, position: Position) -> Option<usize> {
        if !self.holds(position) {
            return None;
        }

        Some(usize::from(position.y) * usize::from(self.width) + usize::from(position.x))
    }
}

/// Splits a model into its rows.
///
/// Line feeds go first and rows are split on carriage returns, as the reference implementation does.
/// Java's own `split` drops the empty strings at the end, so a model written with a separator after
/// its last row has the same number of rows as one written without; this drops them too, because a
/// model that gained a row of nothing would have that row read as no floor at all.
fn split_rows(model: &str) -> Vec<String> {
    let flattened: String = model.chars().filter(|&c| c != '\n').collect();
    let mut rows: Vec<String> = flattened.split('\r').map(ToOwned::to_owned).collect();

    while rows.last().is_some_and(String::is_empty) {
        rows.pop();
    }

    rows
}

/// Reads one square of a model.
///
/// # The quirk worth knowing
///
/// A character that is neither `x`, nor blank, nor a digit, nor a letter comes out as height nine:
/// the reference implementation adds ten to the character's place in the alphabet, and a character
/// that is not in the alphabet has place -1. Nothing in the sixty models it ships reaches this, but
/// a hotel that has edited one by hand may, and a room whose floor quietly changed height would be
/// a worse surprise than a room that keeps doing what it always did.
fn read_square(square: char) -> (TileState, u8) {
    // The reference implementation trims the square before reading it, and Java trims everything up
    // to and including a space -- so a space, a tab or a byte below them all mean height zero.
    if square <= ' ' {
        return (TileState::Open, 0);
    }

    let square = square.to_ascii_lowercase();
    if square == 'x' {
        return (TileState::Invalid, 0);
    }

    if let Some(digit) = square.to_digit(10) {
        // A single base ten digit is at most nine, so this never gives anything up.
        return (TileState::Open, u8::try_from(digit).unwrap_or(0));
    }

    // Ten plus the letter's place in the alphabet -- and ten plus minus one, which is nine, for a
    // character that has no place in it.
    let model_height = ('a'..='z')
        .position(|letter| letter == square)
        .and_then(|place| u8::try_from(place).ok())
        .map_or(9, |place| place.saturating_add(10));

    (TileState::Open, model_height)
}

/// A position from a pair of indices inside a model that has already been measured.
fn position_at(x: usize, y: usize) -> Position {
    Position::new(truncate(x), truncate(y))
}

/// Cuts a measured size down to the width of a coordinate.
///
/// Every caller has already checked the size against [`MAX_SIDE`], so nothing is ever cut.
#[expect(
    clippy::cast_possible_truncation,
    reason = "sizes are checked against MAX_SIDE, which is far below u16::MAX, before this is called"
)]
const fn truncate(value: usize) -> u16 {
    value as u16
}

/// As [`truncate`], for a coordinate already known to be inside the floor.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "callers check the value is inside the floor, which is at most MAX_SIDE a side"
)]
const fn truncate_i32(value: i32) -> u16 {
    value as u16
}

/// As [`truncate`], for a step already known to land on the floor.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "callers check the step lands inside the floor before this is called"
)]
const fn truncate_i64(value: i64) -> u16 {
    value as u16
}
