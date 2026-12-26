//! Recolouring a part, and the hex colours the catalogue stores.

use image::RgbaImage;

/// A colour a part is tinted with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Mask {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
}

impl Mask {
    /// The colour a part is tinted with when its colour id names nothing: no tint at all.
    pub const WHITE: Self = Self {
        r: 0xff,
        g: 0xff,
        b: 0xff,
    };

    /// The colour a `guilds_elements` hex value names, or [`Mask::WHITE`] when it names none.
    ///
    /// Mirrors the reference implementation, which parses the value as a signed 32-bit integer and
    /// falls back to white on any failure. So `"ffffff"` and `"FFD601"` work, while `""`,
    /// `"ffffffff"` (too large for an `i32`) and `"nope"` all come out white rather than refusing
    /// to draw.
    #[must_use]
    pub fn from_hex(value: &str) -> Self {
        match i32::from_str_radix(value, 16) {
            Ok(rgb) => {
                // Only the low 24 bits are a colour; the alpha of the parsed value is ignored, as
                // the reference implementation's `new Color(int)` sets it to fully opaque.
                let rgb = rgb as u32;
                Self {
                    r: ((rgb >> 16) & 0xff) as u8,
                    g: ((rgb >> 8) & 0xff) as u8,
                    b: (rgb & 0xff) as u8,
                }
            }
            Err(_) => Self::WHITE,
        }
    }

    /// True when tinting with this colour leaves every pixel as it was.
    #[must_use]
    pub const fn is_identity(self) -> bool {
        self.r == 0xff && self.g == 0xff && self.b == 0xff
    }
}

/// One channel of the multiply, with the reference implementation's rounding.
///
/// Java computes `channel / 255 * mask / 255` in `f32` and then turns it back into a byte with
/// `(int) (value * 255 + 0.5)`. Doing the same here — rather than the tidier integer
/// `(c * m + 127) / 255` — keeps the output identical for every one of the 65 536 input pairs.
#[inline]
fn multiply(channel: u8, mask: u8) -> u8 {
    let value = (f32::from(channel) / 255.0) * (f32::from(mask) / 255.0);
    (value * 255.0 + 0.5) as u8
}

/// Tints every pixel of `image` with `mask`, in place.
///
/// Fully transparent pixels are left untouched, as in the reference implementation, and alpha is
/// never changed: the mask is always opaque, so multiplying by its alpha is a no-op.
pub fn recolour(image: &mut RgbaImage, mask: Mask) {
    if mask.is_identity() {
        return;
    }
    for pixel in image.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        if a == 0 {
            continue;
        }
        pixel.0 = [
            multiply(r, mask.r),
            multiply(g, mask.g),
            multiply(b, mask.b),
            a,
        ];
    }
}
