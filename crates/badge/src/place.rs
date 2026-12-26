//! Where on a badge a part goes.

use crate::SIZE;

/// Where on a badge a part goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Place {
    /// `0`, and `9`.
    TopLeft,
    /// `1`.
    Top,
    /// `2`.
    TopRight,
    /// `3`.
    Left,
    /// `4`.
    Middle,
    /// `5`.
    Right,
    /// `6`.
    BottomLeft,
    /// `7`.
    Bottom,
    /// `8`.
    BottomRight,
}

impl Place {
    /// The place a digit stands for.
    ///
    /// Nine places leave one digit without its own. It is the first place again, as is anything
    /// that is not a digit.
    #[must_use]
    pub const fn of(digit: u16) -> Self {
        match digit {
            1 => Self::Top,
            2 => Self::TopRight,
            3 => Self::Left,
            4 => Self::Middle,
            5 => Self::Right,
            6 => Self::BottomLeft,
            7 => Self::Bottom,
            8 => Self::BottomRight,
            _ => Self::TopLeft,
        }
    }

    /// How far from the left and from the top of the badge a picture of this size starts here.
    #[must_use]
    pub const fn corner(self, width: usize, height: usize) -> (usize, usize) {
        let right = SIZE.saturating_sub(width);
        let bottom = SIZE.saturating_sub(height);
        // Half of what is left over. An odd pixel goes to the right and to the bottom.
        let (centre, middle) = (right >> 1, bottom >> 1);
        match self {
            Self::TopLeft => (0, 0),
            Self::Top => (centre, 0),
            Self::TopRight => (right, 0),
            Self::Left => (0, middle),
            Self::Middle => (centre, middle),
            Self::Right => (right, middle),
            Self::BottomLeft => (0, bottom),
            Self::Bottom => (centre, bottom),
            Self::BottomRight => (right, bottom),
        }
    }
}
