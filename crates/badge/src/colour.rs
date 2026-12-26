//! The colours parts are tinted with.

use crate::picture::{Pixel, share};

/// A colour a part is tinted with: how much red, green and blue it leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Colour(pub [u8; 3]);

impl Colour {
    /// The colour that leaves everything as it is.
    pub const WHITE: Self = Self([255; 3]);

    /// The colour a hotel writes like this: `ffd601`.
    ///
    /// Anything that is not a hexadecimal number of 31 bits and a sign is white. Of one that is, the
    /// last 24 bits count.
    #[must_use]
    pub fn from_hex(text: &str) -> Self {
        i32::from_str_radix(text, 16).map_or(Self::WHITE, |number| {
            let [_, red, green, blue] = number.to_be_bytes();
            Self([red, green, blue])
        })
    }

    /// A pixel in this colour.
    ///
    /// One that can be seen at all cannot be seen through afterwards.
    pub(crate) fn tint(self, pixel: Pixel) -> Pixel {
        let [red, green, blue, alpha] = pixel;
        if alpha == 0 {
            return pixel;
        }
        let Self([reds, greens, blues]) = self;
        [
            share(red, reds),
            share(green, greens),
            share(blue, blues),
            u8::MAX,
        ]
    }
}
