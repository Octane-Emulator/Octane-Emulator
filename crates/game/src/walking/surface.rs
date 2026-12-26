//! What somebody walking finds on a square: something to step onto, a seat, a bed.
//!
//! Walking knows no furniture. It asks the [`Grid`](super::Grid) for these.

use crate::floor::{Direction, Position};

/// What covers a square, to somebody about to step on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    /// Nothing.
    Bare,
    /// A seat, with nothing on top of it.
    Seat,
    /// A bed, with nothing on top of it.
    Bed,
    /// Something else.
    Other,
}

/// What a square offers somebody who steps on it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// What covers it.
    pub cover: Cover,
    /// How high the thing stands that they would step onto, if there is one.
    pub foot: Option<f64>,
    /// How high they stand once they are there.
    pub height: f64,
}

impl Surface {
    /// A square with nothing on it, whose floor is this high.
    #[must_use]
    pub const fn bare(floor: f64) -> Self {
        Self {
            cover: Cover::Bare,
            foot: None,
            height: floor,
        }
    }
}

/// Somewhere to sit or lie.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rest {
    /// The square one sits or lies on.
    pub position: Position,
    /// How high the thing stands.
    pub z: f64,
    /// How high it is, which the client is told as the value of the status.
    pub height: f64,
    /// Which way one faces on it.
    pub facing: Direction,
}

/// What there is to sit on where somebody has come to a stop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Seat {
    /// Nothing. Somebody who sat here gets up.
    None,
    /// Something, but it cannot be sat down on. Somebody who sits on it already stays seated.
    OutOfReach,
    /// Something to sit on.
    Free(Rest),
}
