//! Drawing a badge from its code.

use image::{Rgba, RgbaImage};

use crate::{
    Anchor, BADGE_SIZE, BadgeCode, Catalogue, ElementKind, Mask, PartImages, colour::recolour,
};

/// What a single part contributed to the badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartOutcome {
    /// Both the tinted image and its overlay were drawn.
    DrewBoth,
    /// Only the tinted image was drawn; the element names no overlay, or its image was missing.
    DrewFirst,
    /// Only the overlay was drawn; the tinted image was missing.
    DrewSecond,
    /// The hotel defines no element with this kind and id.
    UnknownElement,
    /// The element exists but none of its images could be loaded.
    NoImages,
}

impl PartOutcome {
    /// True when the part put something on the badge.
    #[must_use]
    pub const fn drew(self) -> bool {
        matches!(self, Self::DrewBoth | Self::DrewFirst | Self::DrewSecond)
    }
}

/// A drawn badge and what each of its parts contributed.
#[derive(Debug, Clone)]
pub struct Composition {
    /// The badge, [`BADGE_SIZE`] square, with a transparent background.
    pub image: RgbaImage,
    /// One entry per part of the code, in draw order.
    pub outcomes: Vec<PartOutcome>,
}

impl Composition {
    /// True when at least one part was drawn.
    #[must_use]
    pub fn drew_anything(&self) -> bool {
        self.outcomes.iter().any(|outcome| outcome.drew())
    }
}

/// Draws the badge a code names, or `None` when none of its parts could be drawn.
///
/// Matches the emulator's own imager: a [`BADGE_SIZE`]-square transparent canvas, then for each
/// part, in code order, its first image tinted with the part's colour, then its second image
/// untinted on top. A part whose element the hotel does not define is skipped, as is a part whose
/// images are all missing; if that leaves nothing drawn at all, the result is `None`, so a caller
/// can fall through to whatever it shows for a badge-less group.
///
/// # The colour quirk
///
/// The colour id is looked up in [`ElementKind::BaseColour`] for **every** part, symbols included —
/// [`ElementKind::SymbolColour`] is never read, even though hotels define it (usually with many
/// more ids than `base_color` has). So a symbol whose colour id is higher than the highest
/// `base_color` id finds nothing and is drawn untinted, in white. This is faithfully reproduced:
/// changing it would silently repaint every existing badge on the hotel.
pub fn compose<C, I>(code: &BadgeCode, catalogue: C, images: I) -> Option<Composition>
where
    C: Catalogue,
    I: PartImages,
{
    let composition = compose_full(code, catalogue, images);
    composition.drew_anything().then_some(composition)
}

/// As [`compose`], but always returns the canvas and the per-part outcomes.
///
/// Useful for diagnosing a badge that comes out blank: the outcomes say whether its elements are
/// unknown to the hotel or their part images are missing.
pub fn compose_full<C, I>(code: &BadgeCode, catalogue: C, images: I) -> Composition
where
    C: Catalogue,
    I: PartImages,
{
    let mut canvas = RgbaImage::new(BADGE_SIZE, BADGE_SIZE);
    let mut outcomes = Vec::with_capacity(code.len());

    for part in code.parts() {
        let Some(element) = catalogue.element(ElementKind::for_part(part.kind), part.id) else {
            outcomes.push(PartOutcome::UnknownElement);
            continue;
        };

        // Always `base_color`, for symbols too. See the note on `compose`.
        let mask = catalogue
            .element(ElementKind::BaseColour, u16::from(part.colour_id))
            .map_or(Mask::WHITE, |colour| Mask::from_hex(&colour.first));

        let anchor = part.anchor();
        let mut drew_first = false;
        let mut drew_second = false;

        if let Some(source) = images.image(&element.first) {
            // Tint a copy: the image store hands out shared, cached part images.
            let mut tinted = source.clone();
            recolour(&mut tinted, mask);
            draw_over(&mut canvas, &tinted, anchor);
            drew_first = true;
        }

        if let Some(source) = element.second().and_then(|value| images.image(value)) {
            draw_over(&mut canvas, source, anchor);
            drew_second = true;
        }

        outcomes.push(match (drew_first, drew_second) {
            (true, true) => PartOutcome::DrewBoth,
            (true, false) => PartOutcome::DrewFirst,
            (false, true) => PartOutcome::DrewSecond,
            (false, false) => PartOutcome::NoImages,
        });
    }

    Composition {
        image: canvas,
        outcomes,
    }
}

/// Blends `part` onto `canvas` at `anchor`, source-over.
///
/// Badge part images carry binary alpha — they come from GIFs, whose transparency is one index, not
/// a gradient — so in practice every pixel takes one of the two fast paths below and the result is
/// identical to the reference implementation's. The general case is still handled correctly, for
/// hotels that replace a part with a soft-edged PNG.
fn draw_over(canvas: &mut RgbaImage, part: &RgbaImage, anchor: Anchor) {
    let (cw, ch) = canvas.dimensions();
    let (pw, ph) = part.dimensions();
    let (ox, oy) = anchor.offset((cw, ch), (pw, ph));

    for py in 0..ph {
        let Some(y) = checked_at(oy, py, ch) else {
            continue;
        };
        for px in 0..pw {
            let Some(x) = checked_at(ox, px, cw) else {
                continue;
            };

            let src = *part.get_pixel(px, py);
            if src.0[3] == 0 {
                continue;
            }
            let dst = canvas.get_pixel_mut(x, y);
            *dst = if src.0[3] == u8::MAX || dst.0[3] == 0 {
                src
            } else {
                blend(src, *dst)
            };
        }
    }
}

/// The canvas coordinate a part pixel lands on, or `None` when it falls outside.
#[inline]
const fn checked_at(offset: i64, pixel: u32, limit: u32) -> Option<u32> {
    let at = offset + pixel as i64;
    if at < 0 || at >= limit as i64 {
        None
    } else {
        Some(at as u32)
    }
}

/// Source-over for the partially transparent case.
fn blend(src: Rgba<u8>, dst: Rgba<u8>) -> Rgba<u8> {
    let sa = f32::from(src.0[3]) / 255.0;
    let da = f32::from(dst.0[3]) / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        return Rgba([0, 0, 0, 0]);
    }
    let mut out = [0u8; 4];
    for channel in 0..3 {
        let s = f32::from(src.0[channel]) / 255.0;
        let d = f32::from(dst.0[channel]) / 255.0;
        let value = s.mul_add(sa, d * da * (1.0 - sa)) / out_a;
        out[channel] = (value * 255.0 + 0.5) as u8;
    }
    out[3] = (out_a * 255.0 + 0.5) as u8;
    Rgba(out)
}
