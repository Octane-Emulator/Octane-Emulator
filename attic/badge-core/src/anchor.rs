//! Where a part sits inside the badge.
//!
//! The reference implementation decides this with a chain of `if`s over the position digit and
//! falls through to the top-left corner for anything it does not name — which is digits `0` and
//! `9`. That chain is reproduced here as an exhaustive `match`, formula for formula.
//!
//! Two of those formulas look interchangeable but are not, so neither is "tidied up" here:
//! the top and bottom rows centre with `(canvas - part) / 2`, while the middle row centres with
//! `canvas / 2 - part / 2`. On a 39-pixel badge the two agree for every part size, but they can
//! differ by a pixel on other canvas sizes, and the point of this crate is to draw what the
//! emulator draws.

/// The nine places a part can be drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Anchor {
    /// Position digit `0` (and `9`, which the reference implementation does not name).
    TopLeft,
    /// Position digit `1`.
    TopCentre,
    /// Position digit `2`.
    TopRight,
    /// Position digit `3`.
    MiddleLeft,
    /// Position digit `4`.
    Centre,
    /// Position digit `5`.
    MiddleRight,
    /// Position digit `6`.
    BottomLeft,
    /// Position digit `7`.
    BottomCentre,
    /// Position digit `8`.
    BottomRight,
}

impl Anchor {
    /// The anchor a position digit selects.
    ///
    /// `0` and `9` both give [`Anchor::TopLeft`]: the reference implementation has no branch for
    /// either and leaves the offset at its `(0, 0)` default.
    #[must_use]
    pub const fn from_digit(digit: u8) -> Self {
        match digit {
            1 => Self::TopCentre,
            2 => Self::TopRight,
            3 => Self::MiddleLeft,
            4 => Self::Centre,
            5 => Self::MiddleRight,
            6 => Self::BottomLeft,
            7 => Self::BottomCentre,
            8 => Self::BottomRight,
            // 0, 9 and — unreachable from a parsed code — anything else.
            _ => Self::TopLeft,
        }
    }

    /// The top-left corner at which a `part`-sized image is drawn on a `canvas`-sized badge.
    ///
    /// Signed, because a part wider or taller than the canvas lands outside it. Part images are
    /// capped at the badge size when they are loaded, so in practice this stays non-negative.
    #[must_use]
    pub const fn offset(self, canvas: (u32, u32), part: (u32, u32)) -> (i64, i64) {
        let (cw, ch) = (canvas.0 as i64, canvas.1 as i64);
        let (pw, ph) = (part.0 as i64, part.1 as i64);

        // Integer division throughout, truncating towards zero, as in the reference implementation.
        let left = 0;
        let top = 0;
        let centre_x_outer = (cw - pw) / 2; // top and bottom rows
        let centre_x_inner = cw / 2 - pw / 2; // middle row
        let right = cw - pw;
        let middle_y = ch / 2 - ph / 2;
        let bottom = ch - ph;

        match self {
            Self::TopLeft => (left, top),
            Self::TopCentre => (centre_x_outer, top),
            Self::TopRight => (right, top),
            Self::MiddleLeft => (left, middle_y),
            Self::Centre => (centre_x_inner, middle_y),
            Self::MiddleRight => (right, middle_y),
            Self::BottomLeft => (left, bottom),
            Self::BottomCentre => (centre_x_outer, bottom),
            Self::BottomRight => (right, bottom),
        }
    }
}
