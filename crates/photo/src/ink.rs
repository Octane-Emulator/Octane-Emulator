//! How something is laid over what is there already.

use polaris_badge::{Pixel, over, share};

use crate::number::byte;

/// How what is drawn is mixed with what is behind it, other than by lying over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Blend {
    Add,
    Subtract,
    Multiply,
    Screen,
    Darken,
    Lighten,
    Difference,
    Overlay,
    HardLight,
}

impl Blend {
    /// The one with this name. Any other name is for lying over what is there.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name.trim().to_lowercase().as_str() {
            "add" => Self::Add,
            "subtract" => Self::Subtract,
            "multiply" => Self::Multiply,
            "screen" => Self::Screen,
            "darken" => Self::Darken,
            "lighten" => Self::Lighten,
            "difference" => Self::Difference,
            "overlay" => Self::Overlay,
            "hardlight" | "hard-light" => Self::HardLight,
            _ => return None,
        })
    }

    /// The two colours mixed, for those that mix each colour by itself.
    fn mix(self, below: f32, above: f32) -> f32 {
        match self {
            Self::Multiply => below * above / 255.0,
            Self::Screen => 255.0 - (255.0 - below) * (255.0 - above) / 255.0,
            Self::Darken => below.min(above),
            Self::Lighten => below.max(above),
            Self::Difference => (below - above).abs(),
            Self::Overlay => hard_light(above, below),
            Self::HardLight => hard_light(below, above),
            Self::Add | Self::Subtract => above,
        }
    }

    fn lay(self, above: Pixel, below: Pixel, opacity: u8) -> Pixel {
        let [red, green, blue, alpha] = above.map(f32::from);
        let [red_below, green_below, blue_below, alpha_below] = below.map(f32::from);
        let covers = alpha / 255.0 * (f32::from(opacity) / 255.0);
        if covers <= 0.0 {
            return below;
        }
        let there = alpha_below / 255.0;
        let solid = covers + there * (1.0 - covers);
        let colour = |above: f32, below: f32| {
            let mixed = match self {
                Self::Add => covers * above + there * below,
                Self::Subtract => there * below - covers * above,
                _ => {
                    let mixed = (1.0 - there) * above + there * self.mix(below, above);
                    covers * mixed + (1.0 - covers) * there * below
                }
            };
            byte((mixed / solid).clamp(0.0, 255.0))
        };
        [
            colour(red, red_below),
            colour(green, green_below),
            colour(blue, blue_below),
            byte(solid * 255.0),
        ]
    }
}

/// `above` as a hard light on `below`. The other way round it is an overlay.
fn hard_light(below: f32, above: f32) -> f32 {
    if above < 128.0 {
        2.0 * below * above / 255.0
    } else {
        255.0 - 2.0 * (255.0 - below) * (255.0 - above) / 255.0
    }
}

/// How something is drawn.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ink {
    /// How much of it one sees, of 255.
    pub(crate) opacity: u8,
    /// How it is mixed with what is behind it, if it does not just lie over that.
    pub(crate) blend: Option<Blend>,
}

impl Ink {
    /// What it is drawn with when nothing is said about it.
    pub(crate) const PLAIN: Self = Self {
        opacity: u8::MAX,
        blend: None,
    };

    pub(crate) fn lay(self, above: Pixel, below: Pixel) -> Pixel {
        if let Some(blend) = self.blend {
            return blend.lay(above, below, self.opacity);
        }
        let [red, green, blue, alpha] = above;
        over([red, green, blue, share(self.opacity, alpha)], below)
    }

    /// The same for a picture that is turned on its way. The emulator multiplies its colours by how solid they are before
    /// anything else then, which rounds them once more.
    pub(crate) fn lay_turned(self, above: Pixel, below: Pixel) -> Pixel {
        let [red, green, blue, alpha] = above;
        if self.blend.is_some() {
            let whole = |colour| {
                let colour = f32::from(share(alpha, colour));
                byte((colour * 255.0 / f32::from(alpha)).min(255.0))
            };
            return match alpha {
                0 => below,
                u8::MAX => self.lay(above, below),
                _ => self.lay([whole(red), whole(green), whole(blue), alpha], below),
            };
        }
        polaris_badge::over_shares(
            [red, green, blue].map(|colour| share(self.opacity, share(alpha, colour))),
            share(self.opacity, alpha),
            below,
        )
    }
}
