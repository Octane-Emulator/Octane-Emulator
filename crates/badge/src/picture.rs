//! Pictures, and laying one over another.

use crate::Place;

/// How wide and how high a badge is, in pixels.
pub const SIZE: usize = 39;

/// Red, green, blue and how solid it is, from 0 for not there at all.
pub type Pixel = [u8; 4];

/// A picture no larger than a badge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<Pixel>,
}

impl Picture {
    /// A picture of this size, from its pixels, row by row.
    ///
    /// `None` if it is empty or larger than a badge, or if that is not how many pixels it has.
    #[must_use]
    pub fn new(width: usize, height: usize, pixels: Vec<Pixel>) -> Option<Self> {
        let sides = 1..=SIZE;
        let fits = sides.contains(&width) && sides.contains(&height);
        (fits && pixels.len() == width * height).then_some(Self {
            width,
            height,
            pixels,
        })
    }

    /// A badge with nothing on it.
    pub(crate) fn blank() -> Self {
        Self {
            width: SIZE,
            height: SIZE,
            pixels: vec![[0; 4]; SIZE * SIZE],
        }
    }

    /// How many pixels wide it is.
    #[must_use]
    pub const fn width(&self) -> usize {
        self.width
    }

    /// How many pixels high it is.
    #[must_use]
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Its pixels, row by row.
    #[must_use]
    pub fn pixels(&self) -> &[Pixel] {
        &self.pixels
    }

    /// Lays a picture over this badge, with every pixel of it changed like this first.
    pub(crate) fn lay(&mut self, layer: &Self, place: Place, change: impl Fn(Pixel) -> Pixel) {
        let (left, top) = place.corner(layer.width, layer.height);
        let rows = self.pixels.chunks_exact_mut(self.width).skip(top);
        for (row, above) in rows.zip(layer.pixels.chunks_exact(layer.width)) {
            for (pixel, &above) in row.iter_mut().skip(left).zip(above) {
                *pixel = over(change(above), *pixel);
            }
        }
    }
}

/// `above` seen over `below`.
///
/// What shows through is rounded at each step, as in the reference implementation, so a pixel that
/// is hardly there may come out in a slightly different colour even over nothing.
#[must_use]
pub fn over(above: Pixel, below: Pixel) -> Pixel {
    let [red, green, blue, alpha] = above;
    let colours = [red, green, blue].map(|colour| share(alpha, colour));
    over_shares(colours, alpha, below)
}

/// The same for a pixel whose colours have been multiplied by how solid it is.
#[must_use]
pub fn over_shares([red, green, blue]: [u8; 3], alpha: u8, below: Pixel) -> Pixel {
    let [red_below, green_below, blue_below, alpha_below] = below;
    match alpha {
        0 => return below,
        u8::MAX => return [red, green, blue, alpha],
        _ => {}
    }
    let shows_through = share(u8::MAX - alpha, alpha_below);
    let solid = alpha + shows_through;
    let mix = |above: u8, below| {
        let mixed = above.saturating_add(share(shows_through, below));
        unshare(mixed, solid)
    };
    [
        mix(red, red_below),
        mix(green, green_below),
        mix(blue, blue_below),
        solid,
    ]
}

/// As much of `amount` as `of` is of 255, rounded.
#[must_use]
pub fn share(amount: u8, of: u8) -> u8 {
    // 0x10101 is 255 parts of 2 to the 32nd, near enough for any two bytes.
    let [share, ..] = (u32::from(amount) * u32::from(of) * 0x01_0101 + HALF).to_be_bytes();
    share
}

/// What `share` is of `whole`, in parts of 255: all of it if it is more.
fn unshare(share: u8, whole: u8) -> u8 {
    if share >= whole {
        return u8::MAX;
    }
    let whole = u32::from(whole);
    // Rounding the one step, and not the outcome, decides what becomes of an exact half.
    let step = (0xff00_0000 + (whole >> 1)).div_euclid(whole);
    let [unshared, ..] = (u32::from(share) * step + HALF).to_be_bytes();
    unshared
}

/// Half of what the first of four bytes counts, to round it.
const HALF: u32 = 0x0080_0000;
