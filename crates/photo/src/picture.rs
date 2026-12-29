//! Pictures, and what is done with a whole one.

use jpeg_encoder::{ColorType, Encoder, EncodingError, SamplingFactor};
use polaris_badge::{Pixel, share};

use crate::area::Area;
use crate::ink::Ink;
use crate::number::{count, rounded};

/// A picture: the red, green, blue and opacity of each point, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// How wide it is.
    pub width: u32,
    /// How high.
    pub height: u32,
    /// Its points.
    pub points: Vec<Pixel>,
}

impl Picture {
    /// One that is all of one colour. With a side of nothing there is nothing of it.
    pub(crate) fn plain((width, height): (i64, i64), colour: Pixel) -> Self {
        let side = |side: i64| u32::try_from(side.max(0)).unwrap_or(0);
        Self {
            width: side(width),
            height: side(height),
            points: vec![colour; count(width) * count(height)],
        }
    }

    /// One that nothing is on.
    pub(crate) fn blank(size: (i64, i64)) -> Self {
        Self::plain(size, [0; 4])
    }

    pub(crate) fn size(&self) -> (i64, i64) {
        (self.width.into(), self.height.into())
    }

    fn index(&self, x: i64, y: i64) -> Option<usize> {
        let is_in = (0..self.width.into()).contains(&x) && (0..self.height.into()).contains(&y);
        is_in.then(|| count(y * i64::from(self.width) + x))
    }

    /// The point there, if it is within the picture.
    pub(crate) fn at(&self, x: i64, y: i64) -> Option<Pixel> {
        self.points.get(self.index(x, y)?).copied()
    }

    pub(crate) fn at_mut(&mut self, x: i64, y: i64) -> Option<&mut Pixel> {
        let index = self.index(x, y)?;
        self.points.get_mut(index)
    }

    /// How many bytes its points take.
    pub(crate) fn weight(&self) -> usize {
        self.points.len() * size_of::<Pixel>() + 64
    }

    /// Puts another one in it as it is, whatever was there.
    pub(crate) fn copy(&mut self, picture: &Self, (left, top): (i64, i64)) {
        for (y, row) in (top..).zip(picture.rows()) {
            for (x, &point) in (left..).zip(row) {
                if let Some(own) = self.at_mut(x, y) {
                    *own = point;
                }
            }
        }
    }

    /// Its rows, from the top.
    pub(crate) fn rows(&self) -> impl DoubleEndedIterator<Item = &[Pixel]> {
        self.points.chunks_exact(count(self.width.into()).max(1))
    }

    /// The same with other points.
    pub(crate) fn with(&self, points: Vec<Pixel>) -> Self {
        Self { points, ..*self }
    }

    /// The same, seen in a mirror beside it.
    pub(crate) fn mirrored(&self) -> Self {
        let points = self.rows().flat_map(|row| row.iter().rev().copied());
        self.with(points.collect())
    }

    /// Draws another one on it, with its first point there.
    pub(crate) fn draw(&mut self, picture: &Self, to: (i64, i64), ink: Ink) {
        let (left, top) = to;
        let (width, height) = picture.size();
        let (own_width, own_height) = self.size();
        for y in top.max(0)..top.saturating_add(height).min(own_height) {
            self.draw_row(
                picture,
                to,
                (y, left.max(0)..left.saturating_add(width).min(own_width)),
                ink,
            );
        }
    }

    fn draw_row(
        &mut self,
        picture: &Self,
        (left, top): (i64, i64),
        (y, span): (i64, std::ops::Range<i64>),
        ink: Ink,
    ) {
        for x in span {
            if let (Some(above), Some(below)) = (picture.at(x - left, y - top), self.at_mut(x, y)) {
                *below = ink.lay(above, *below);
            }
        }
    }

    /// The same, but only where there is to be something of it.
    pub(crate) fn draw_within(&mut self, picture: &Self, to: (i64, i64), within: &Area, ink: Ink) {
        for span in within.spans() {
            self.draw_row(picture, to, span, ink);
        }
    }

    /// Fills a part of it with a colour that nothing shows through.
    pub(crate) fn fill(&mut self, area: &Area, colour: Pixel) {
        for (y, span) in area.spans() {
            for x in span {
                if let Some(point) = self.at_mut(x, y) {
                    *point = colour;
                }
            }
        }
    }

    /// The same at half its size, with every other point of it.
    #[must_use]
    pub fn halved(&self) -> Self {
        let half = |side: i64| (side >> 1).max(1);
        let (width, height) = self.size();
        let rows = self.rows().skip(1).step_by(2);
        let points = rows.flat_map(|row| row.iter().skip(1).step_by(2).copied());
        Self {
            points: points.collect(),
            ..Self::blank((half(width), half(height)))
        }
        .redrawn()
    }

    /// The same as a JPEG, on white where one can see through it.
    ///
    /// # Errors
    ///
    /// [`EncodingError`] when it is larger than one can be.
    pub fn jpeg(&self) -> Result<Vec<u8>, EncodingError> {
        const QUALITY: u8 = 90;
        let side = |side: u32| {
            let error = || EncodingError::Write("it is too large".to_owned());
            u16::try_from(side).map_err(|_| error())
        };
        let points = self.points.iter().flat_map(|&[red, green, blue, opacity]| {
            let white = share(u8::MAX, u8::MAX - opacity);
            [red, green, blue].map(|colour| share(colour, opacity).saturating_add(white))
        });
        let points: Vec<u8> = points.collect();
        let mut file = Vec::new();
        let mut encoder = Encoder::new(&mut file, QUALITY);
        encoder.set_sampling_factor(SamplingFactor::F_2_2);
        let (width, height) = (side(self.width)?, side(self.height)?);
        encoder.encode(&points, width, height, ColorType::Rgb)?;
        Ok(file)
    }

    /// The same as it is once it has been drawn on a blank one. Colours of what one can see through come out a little
    /// different.
    pub(crate) fn redrawn(&self) -> Self {
        let points = self.points.iter();
        self.with(points.map(|&point| Ink::PLAIN.lay(point, [0; 4])).collect())
    }

    /// The same in another size, where each point is what there was of the picture under it.
    #[must_use]
    pub fn resized(&self, (width, height): (i64, i64)) -> Self {
        let (own_width, own_height) = self.size();
        let is_nothing = [width, height, own_width, own_height].contains(&0);
        if is_nothing {
            return Self::blank((width, height));
        }
        let mut points = Vec::with_capacity(count(width) * count(height));
        let mut mixed = vec![[0.0; 4]; count(width)];
        // How much there is still to take of the row that is made, and of the row that is read.
        let mut wanted = own_height;
        for row in self.rows() {
            let mut left = height;
            while left > 0 {
                let taken = left.min(wanted);
                mix_row(row, (own_width, width), taken, &mut mixed);
                wanted -= taken;
                left -= taken;
                if wanted > 0 {
                    continue;
                }
                let all = real32(own_width) * real32(own_height);
                let made: Vec<Pixel> = mixed.iter().map(|sums| averaged(*sums, all)).collect();
                points.extend_from_slice(&made);
                while taken == own_height && left >= taken {
                    left -= taken;
                    points.extend_from_slice(&made);
                }
                mixed.fill([0.0; 4]);
                wanted = own_height;
            }
        }
        let size = Self::blank((width, 0));
        Self {
            height: u32::try_from(height).unwrap_or(0),
            points,
            ..size
        }
        .redrawn()
    }
}

fn real32(number: i64) -> f32 {
    crate::number::single(crate::number::real(number))
}

/// Adds what a row has to those that are made of it.
fn mix_row(row: &[Pixel], (from, to): (i64, i64), rows: i64, mixed: &mut [[f32; 4]]) {
    let mut sums = mixed.iter_mut();
    let Some(mut sum) = sums.next() else {
        return;
    };
    let mut wanted = from;
    for &[red, green, blue, alpha] in row {
        let solid = f32::from(alpha);
        let share = |colour: u8| {
            let colour = f32::from(colour);
            if alpha == u8::MAX {
                colour
            } else {
                colour * (solid / 255.0)
            }
        };
        let point = [share(red), share(green), share(blue), solid];
        let mut left = to;
        while left > 0 {
            let taken = left.min(wanted);
            let weight = real32(taken) * real32(rows);
            for (sum, part) in sum.iter_mut().zip(point) {
                *sum += weight * part;
            }
            left -= taken;
            wanted -= taken;
            if wanted == 0 {
                wanted = from;
                let Some(next) = sums.next() else {
                    break;
                };
                sum = next;
            }
        }
    }
}

/// The point that some points come to.
fn averaged([red, green, blue, solid]: [f32; 4], all: f32) -> Pixel {
    let nearest = |number: f32| rounded(f64::from(number)).clamp(0, 255);
    let alpha = nearest(solid / all);
    let weight = if (1..255).contains(&alpha) {
        solid / 255.0
    } else {
        all
    };
    [red / weight, green / weight, blue / weight]
        .map(nearest)
        .into_iter()
        .chain([alpha])
        .map(|number| u8::try_from(number).unwrap_or(u8::MAX))
        .collect::<Vec<_>>()
        .try_into()
        .unwrap_or_default()
}
