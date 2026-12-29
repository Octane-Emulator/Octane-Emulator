//! What a picture has to be, and what is made of it.

use std::collections::BTreeMap;

use polaris_photo::Picture;

/// How wide and how high one is.
pub const SIDE: u32 = 40;
/// The most bytes there may be of one.
pub const LARGEST: usize = 40_960;
/// How opaque a point has to be to be there at all.
const THERE: u8 = 128;
/// How many colours a GIF has.
const COLOURS: usize = 256;

/// Why a picture is not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// There is nothing.
    Empty,
    /// There is too much of it.
    TooLarge,
    /// It is of another kind.
    NoPng,
    /// It does not say how large it is.
    NoHeader,
    /// It has another size.
    Size,
    /// It cannot be read.
    Unreadable,
}

impl Fault {
    /// What the client knows it by, and what it says in words.
    #[must_use]
    pub const fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Empty => ("empty", "Badge image is empty."),
            Self::TooLarge => ("too_large", "Badge image exceeds 40960 bytes."),
            Self::NoPng => ("invalid_image", "Badge image must be a PNG."),
            Self::NoHeader => ("invalid_image", "Badge image header could not be read."),
            Self::Size => ("wrong_dimensions", "Badge image must be 40x40 pixels."),
            Self::Unreadable => ("invalid_image", "Badge image could not be decoded."),
        }
    }
}

/// How large a PNG says that it is, if it does.
fn size(rest: &[u8]) -> Option<(u32, u32)> {
    let (length, rest) = rest.split_first_chunk::<4>()?;
    let (kind, rest) = rest.split_first_chunk::<4>()?;
    let (width, rest) = rest.split_first_chunk::<4>()?;
    let (height, rest) = rest.split_first_chunk::<4>()?;
    let [depth, colours, packed, filtered, laced, ..] = rest else {
        return None;
    };
    let is_right = u32::from_be_bytes(*length) == 13
        && kind == b"IHDR"
        && matches!(
            (colours, depth),
            (0, 1 | 2 | 4 | 8 | 16) | (3, 1 | 2 | 4 | 8) | (2 | 4 | 6, 8 | 16)
        )
        && (*packed, *filtered) == (0, 0)
        && *laced <= 1;
    let (width, height) = (u32::from_be_bytes(*width), u32::from_be_bytes(*height));
    let is_there = |side: u32| i32::try_from(side).is_ok_and(|side| side > 0);
    (is_right && is_there(width) && is_there(height)).then_some((width, height))
}

/// Reads one that somebody has drawn.
///
/// # Errors
///
/// [`Fault`] when it is not what it has to be.
pub fn read(file: &[u8]) -> Result<Picture, Fault> {
    if file.is_empty() {
        return Err(Fault::Empty);
    }
    if file.len() > LARGEST {
        return Err(Fault::TooLarge);
    }
    let rest = file.strip_prefix(b"\x89PNG\r\n\x1a\n");
    let size = size(rest.ok_or(Fault::NoPng)?).ok_or(Fault::NoHeader)?;
    if size != (SIDE, SIDE) {
        return Err(Fault::Size);
    }
    Picture::read(file, |width, height| (width, height) == (SIDE, SIDE))
        .map_err(|_| Fault::Unreadable)
}

/// The colour each point has in a GIF, and the colours. The first of them is none at all. A colour for which there is no
/// room is none either.
#[must_use]
pub fn indexed(picture: &Picture) -> (Vec<u8>, Vec<[u8; 3]>) {
    let mut colours = vec![[0; 3]];
    let mut known = BTreeMap::new();
    let points = picture.points.iter().map(|&[red, green, blue, opacity]| {
        if opacity < THERE {
            return 0;
        }
        let colour = [red, green, blue];
        if let Some(&index) = known.get(&colour) {
            return index;
        }
        match u8::try_from(colours.len()) {
            Ok(index) if colours.len() < COLOURS => {
                colours.push(colour);
                known.insert(colour, index);
                index
            }
            _ => 0,
        }
    });
    let points = points.collect();
    (points, colours)
}

/// A picture as a GIF.
///
/// # Errors
///
/// [`gif::EncodingError`] when it cannot be made.
pub fn gif(picture: &Picture) -> Result<Vec<u8>, gif::EncodingError> {
    let (points, colours) = indexed(picture);
    let side = |side: u32| u16::try_from(side).unwrap_or(u16::MAX);
    let (width, height) = (side(picture.width), side(picture.height));
    let mut file = Vec::new();
    let mut encoder = gif::Encoder::new(&mut file, width, height, colours.as_flattened())?;
    encoder.write_frame(&gif::Frame {
        width,
        height,
        transparent: Some(0),
        buffer: points.into(),
        ..gif::Frame::default()
    })?;
    drop(encoder);
    Ok(file)
}
