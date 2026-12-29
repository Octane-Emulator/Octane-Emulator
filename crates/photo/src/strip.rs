//! Pictures that move, cut to a strip for the top of somebody's profile.

use std::io::Cursor;

use gif::{ColorOutput, DecodeOptions, DisposalMethod, Encoder, EncodingError, Frame, Repeat};
use polaris_badge::{Pixel, share};

use crate::decode::frame_points;
use crate::number::{count, real, rounded, whole};
use crate::picture::Picture;

/// How wide a strip is, and how high.
const WIDTH: i64 = 640;
const HEIGHT: i64 = 110;
/// How much larger the place is in which somebody moves it about.
const DESK: f64 = 2.0;
/// How far somebody can go into a picture there, once it fills the place.
const DEEPEST: f64 = 8.0;
/// How many pictures one may be made of.
const MOST: usize = 120;
/// How wide and how high it may be.
const LARGEST: i64 = 2048;
/// How dark it is beside a picture that does not fill the strip.
const SHADE: u8 = 110;
/// How long a picture stays that does not say so, in hundredths of a second.
const USUAL: u16 = 10;

/// Where somebody has put a picture in a place twice as large as the strip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// How much larger it is made.
    pub scale: f64,
    /// Where its middle is, from the left.
    pub x: f64,
    /// And from the top.
    pub y: f64,
    /// Whether its points are to stay sharp.
    pub is_sharp: bool,
}

/// Why there is no strip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NoStrip {
    /// It is no picture that moves.
    #[error("it cannot be read")]
    Unreadable,
    /// It is larger or longer than it may be.
    #[error("there is too much of it")]
    TooLarge,
}

/// One picture of a strip: red, green and blue of each point, and how long it stays in hundredths of a second.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Still {
    /// Its points, row by row.
    pub points: Vec<u8>,
    /// How long it stays.
    pub stays: u16,
}

/// The pictures of a strip, one after another and then over again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Strip(pub Vec<Still>);

fn clamped(middle: f64, length: f64, place: f64) -> f64 {
    let half = length / 2.0;
    if length <= place {
        place / 2.0
    } else {
        middle.max(place - half).min(half)
    }
}

impl Spot {
    /// The nearest one that somebody can have put a picture of this size in.
    #[must_use]
    pub fn within(self, (width, height): (i64, i64)) -> Self {
        let (width, height) = (real(width), real(height));
        let (wide, high) = (real(WIDTH) * DESK, real(HEIGHT) * DESK);
        let (across, down) = (wide / width, high / height);
        let scale = self.scale.max(across.min(down));
        let scale = scale.min(across.max(down) * DEEPEST);
        Self {
            scale,
            x: clamped(self.x, width * scale, wide),
            y: clamped(self.y, height * scale, high),
            is_sharp: self.is_sharp,
        }
    }
}

/// Half of a number, without what is behind the point.
const fn halved(number: i64) -> i64 {
    if number < 0 {
        -((-number) >> 1)
    } else {
        number >> 1
    }
}

/// How far into a source something is, in parts of 2^32.
fn fixed(number: f64) -> i64 {
    whole(number * 4_294_967_296.0)
}

/// The two points beside one another that a point of the target lies between, and how far it is to the second in 256 parts.
fn between(at: i64, longest: i64) -> (i64, i64, i64) {
    let at = at - (1 << 31);
    let first = at >> 32;
    let part = (at >> 24) & 0xff;
    let last = longest - 1;
    (first.clamp(0, last), (first + 1).clamp(0, last), part)
}

/// The point of a source that is under the middle of this one of the target. Where that is right between two, it is the
/// second for the first that is drawn, and then the first: Java adds up steps that are a little too short.
fn nearest(at: i64, is_first: bool, own: i64, side: i64) -> i64 {
    let (far, all) = ((2 * at + 1) * own, 2 * side);
    let is_between = far.rem_euclid(all) == 0;
    let is_exact = is_first || own.rem_euclid(side) == 0;
    far.div_euclid(all) - i64::from(is_between && !is_exact)
}

/// A point with its colours as strong as it is opaque.
fn strong(point: Option<Pixel>) -> [i64; 4] {
    let [red, green, blue, opacity] = point.unwrap_or_default();
    let colour = |colour| i64::from(share(colour, opacity));
    [colour(red), colour(green), colour(blue), opacity.into()]
}

/// What a picture is drawn on.
struct Canvas(Vec<u8>);

impl Canvas {
    /// Lays a point over one of them.
    fn lay(&mut self, x: i64, y: i64, colours: [u8; 3], opacity: u8) {
        let first = count(y * WIDTH + x) * 3;
        let below = self.0.iter_mut().skip(first).take(3);
        for (below, colour) in below.zip(colours) {
            *below = colour.saturating_add(share(*below, u8::MAX - opacity));
        }
    }

    /// Draws a picture in this place, as large as that is.
    fn draw(&mut self, picture: &Picture, to: [i64; 4], is_sharp: bool) {
        let [left, top, width, height] = to;
        if width <= 0 || height <= 0 {
            return;
        }
        let (own_width, own_height) = picture.size();
        let step = |own: i64, side: i64| real(own) / real(side);
        let (across, down) = (step(own_width, width), step(own_height, height));
        let (first_x, first_y) = (left.max(0), top.max(0));
        let start = |first: i64, edge: i64, step: f64| fixed((real(first - edge) + 0.5) * step);
        let (start_x, start_y) = (start(first_x, left, across), start(first_y, top, down));
        let (step_x, step_y) = (fixed(across), fixed(down));
        for y in first_y..(top + height).min(HEIGHT) {
            for x in first_x..(left + width).min(WIDTH) {
                if is_sharp {
                    let own_x = nearest(x - left, x == first_x, own_width, width);
                    let own_y = nearest(y - top, y == first_y, own_height, height);
                    if let Some([red, green, blue, u8::MAX]) = picture.at(own_x, own_y) {
                        self.lay(x, y, [red, green, blue], u8::MAX);
                    }
                    continue;
                }
                let (left, right, far_x) = between(start_x + (x - first_x) * step_x, own_width);
                let (upper, lower, far_y) = between(start_y + (y - first_y) * step_y, own_height);
                let row = |row| {
                    let (first, second) = (picture.at(left, row), picture.at(right, row));
                    let both = strong(first).into_iter().zip(strong(second));
                    both.map(|(first, second)| (first << 8) + (second - first) * far_x)
                };
                let mixed = row(upper).zip(row(lower)).map(|(upper, lower)| {
                    let mixed = (upper << 8) + (lower - upper) * far_y;
                    u8::try_from((mixed + (1 << 15)) >> 16).unwrap_or(u8::MAX)
                });
                let mut mixed = mixed;
                let mut next = || mixed.next().unwrap_or_default();
                let colours = [next(), next(), next()];
                self.lay(x, y, colours, next());
            }
        }
    }
}

/// A picture as it is seen on the strip. Where it leaves some of that empty there is a darker one behind it.
fn placed(picture: &Picture, spot: Spot) -> Vec<u8> {
    let size = picture.size();
    let spot = spot.within(size);
    let scale = spot.scale / DESK;
    let (own_width, own_height) = (real(size.0), real(size.1));
    let (width, height) = (own_width * scale, own_height * scale);
    let (x, y) = (spot.x / DESK - width / 2.0, spot.y / DESK - height / 2.0);
    let (wide, high) = (real(WIDTH), real(HEIGHT));
    let mut canvas = Canvas(vec![0; count(WIDTH * HEIGHT) * 3]);
    if x > 0.0 || y > 0.0 || x + width < wide || y + height < high {
        let cover = (wide / own_width).max(high / own_height);
        let covers = |own: f64| whole((own * cover).ceil());
        let (width, height) = (covers(own_width), covers(own_height));
        let to = [
            halved(WIDTH - width),
            halved(HEIGHT - height),
            width,
            height,
        ];
        canvas.draw(picture, to, spot.is_sharp);
        for point in &mut canvas.0 {
            *point = share(*point, u8::MAX - SHADE);
        }
    }
    let to = [x, y, width, height].map(rounded);
    canvas.draw(picture, to, spot.is_sharp);
    canvas.0
}

/// Draws a part of the picture over what was there.
fn overlay(canvas: &mut Picture, frame: &Frame<'_>, points: Option<&[u8]>) {
    let (left, top) = (i64::from(frame.left), i64::from(frame.top));
    let width = count(frame.width.into()).max(1);
    let (points, _) = points.unwrap_or_default().as_chunks::<4>();
    // Without points it is what was there that goes.
    let is_gone = points.is_empty();
    for (row, y) in (0..count(frame.height.into())).zip(top..) {
        let mut row = points.iter().skip(row * width);
        for x in left..left + i64::from(frame.width) {
            let point = row.next().copied().unwrap_or_default();
            if (is_gone || point.last() != Some(&0))
                && let Some(own) = canvas.at_mut(x, y)
            {
                *own = point;
            }
        }
    }
}

impl Strip {
    /// Makes one of a GIF.
    ///
    /// # Errors
    ///
    /// [`NoStrip`] when it cannot be read, or there is too much of it.
    pub fn cut(file: &[u8], spot: Spot) -> Result<Self, NoStrip> {
        let broken = |_| NoStrip::Unreadable;
        let mut options = DecodeOptions::new();
        options.set_color_output(ColorOutput::RGBA);
        let mut frames = options.read_info(Cursor::new(file)).map_err(broken)?;
        let screen = (i64::from(frames.width()), i64::from(frames.height()));
        let mut canvas: Option<Picture> = None;
        let mut stills = Vec::new();
        while let Some(frame) = frames.next_frame_info().map_err(broken)? {
            let frame = frame.clone();
            let size = (i64::from(frame.width), i64::from(frame.height));
            let canvas = canvas.get_or_insert_with(|| {
                Picture::blank((
                    size.0.max(screen.0).min(LARGEST),
                    size.1.max(screen.1).min(LARGEST),
                ))
            });
            let is_large = |(width, height)| width > LARGEST || height > LARGEST;
            if stills.len() == MOST || is_large(size) || is_large(screen) {
                return Err(NoStrip::TooLarge);
            }
            let laced = (frame.interlaced, u32::from(frame.height));
            let points = frame_points(&mut frames, laced).map_err(broken)?;
            let before = (frame.dispose == DisposalMethod::Previous).then(|| canvas.clone());
            overlay(canvas, &frame, Some(&points));
            stills.push(Still {
                points: placed(canvas, spot),
                // Whoever shows them does the same with those that stay too short.
                stays: if frame.delay < 2 { USUAL } else { frame.delay },
            });
            if frame.dispose == DisposalMethod::Background {
                overlay(canvas, &frame, None);
            } else if let Some(before) = before {
                *canvas = before;
            }
        }
        if stills.is_empty() {
            return Err(NoStrip::Unreadable);
        }
        Ok(Self(stills))
    }

    /// The same as a GIF.
    ///
    /// # Errors
    ///
    /// [`EncodingError`] when it cannot be made.
    pub fn gif(&self) -> Result<Vec<u8>, EncodingError> {
        /// How roughly colours are chosen when there are too many: from 1 to 30.
        const ROUGHLY: i32 = 10;
        let side = |side: i64| u16::try_from(side).unwrap_or(u16::MAX);
        let (width, height) = (side(WIDTH), side(HEIGHT));
        let mut file = Vec::new();
        let mut encoder = Encoder::new(&mut file, width, height, &[])?;
        encoder.set_repeat(Repeat::Infinite)?;
        for still in &self.0 {
            let mut frame = Frame::from_rgb_speed(width, height, &still.points, ROUGHLY);
            frame.delay = still.stays;
            encoder.write_frame(&frame)?;
        }
        drop(encoder);
        Ok(file)
    }
}
