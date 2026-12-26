//! The eight directions a unit or an item can face.

use std::cmp::Ordering;

use crate::tile::Position;

/// One of the eight directions, numbered as the client numbers them: 0 is north, and each step is
/// an eighth turn clockwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Direction {
    /// Towards the top of the screen.
    North,
    /// Up and to the right.
    NorthEast,
    /// To the right.
    East,
    /// Down and to the right.
    SouthEast,
    /// Towards the bottom of the screen.
    South,
    /// Down and to the left.
    SouthWest,
    /// To the left.
    West,
    /// Up and to the left.
    NorthWest,
}

impl Direction {
    /// Every direction, in the order the client numbers them.
    pub const ALL: [Self; 8] = [
        Self::North,
        Self::NorthEast,
        Self::East,
        Self::SouthEast,
        Self::South,
        Self::SouthWest,
        Self::West,
        Self::NorthWest,
    ];

    /// The direction a rotation names, wrapping every eighth turn.
    ///
    /// # A difference from the reference implementation
    ///
    /// The Java takes `rotation % 8` and switches on it, and Java's `%` keeps the sign of its left
    /// operand: a negative rotation matches no case, leaves the offset at zero, and the tile "in
    /// front" comes out as the tile itself. This wraps negatives round instead, so -1 is north-west.
    ///
    /// Nothing the game produces reaches that difference. Item rotations are 0 to 7, and all sixty
    /// room models the reference implementation ships have a door direction of 0, 2, 4 or 6. A
    /// hand-edited model with a negative one would, on Java, put the door's own tile in front of
    /// itself, which is not a behaviour worth keeping.
    #[must_use]
    pub const fn from_rotation(rotation: i32) -> Self {
        match rotation.rem_euclid(8) {
            1 => Self::NorthEast,
            2 => Self::East,
            3 => Self::SouthEast,
            4 => Self::South,
            5 => Self::SouthWest,
            6 => Self::West,
            7 => Self::NorthWest,
            // 0, and nothing else: rem_euclid(8) is 0..=7.
            _ => Self::North,
        }
    }

    /// The direction from one square towards another, however far apart, or nothing when they are
    /// the same square.
    ///
    /// Anything off both axes is a diagonal, even one across and ten down.
    #[must_use]
    pub fn towards(from: Position, to: Position) -> Option<Self> {
        match (to.x.cmp(&from.x), to.y.cmp(&from.y)) {
            (Ordering::Equal, Ordering::Equal) => None,
            (Ordering::Equal, Ordering::Less) => Some(Self::North),
            (Ordering::Greater, Ordering::Less) => Some(Self::NorthEast),
            (Ordering::Greater, Ordering::Equal) => Some(Self::East),
            (Ordering::Greater, Ordering::Greater) => Some(Self::SouthEast),
            (Ordering::Equal, Ordering::Greater) => Some(Self::South),
            (Ordering::Less, Ordering::Greater) => Some(Self::SouthWest),
            (Ordering::Less, Ordering::Equal) => Some(Self::West),
            (Ordering::Less, Ordering::Less) => Some(Self::NorthWest),
        }
    }

    /// How many eighth turns lie between two directions, the short way round: 0 to 4.
    #[must_use]
    pub const fn eighths_from(self, other: Self) -> u8 {
        let apart = self.rotation().abs_diff(other.rotation());
        if apart > 4 { 8 - apart } else { apart }
    }

    /// The number the client knows this direction by.
    #[must_use]
    pub const fn rotation(self) -> u8 {
        match self {
            Self::North => 0,
            Self::NorthEast => 1,
            Self::East => 2,
            Self::SouthEast => 3,
            Self::South => 4,
            Self::SouthWest => 5,
            Self::West => 6,
            Self::NorthWest => 7,
        }
    }

    /// How far one step in this direction moves, in tiles.
    #[must_use]
    pub const fn offset(self) -> (i32, i32) {
        match self {
            Self::North => (0, -1),
            Self::NorthEast => (1, -1),
            Self::East => (1, 0),
            Self::SouthEast => (1, 1),
            Self::South => (0, 1),
            Self::SouthWest => (-1, 1),
            Self::West => (-1, 0),
            Self::NorthWest => (-1, -1),
        }
    }

    /// Whether a step this way crosses a corner rather than an edge, which costs more to walk.
    #[must_use]
    pub const fn is_diagonal(self) -> bool {
        matches!(
            self,
            Self::NorthEast | Self::SouthEast | Self::SouthWest | Self::NorthWest
        )
    }

    /// The direction facing the other way.
    #[must_use]
    pub const fn opposite(self) -> Self {
        Self::from_rotation(self.rotation() as i32 + 4)
    }
}
