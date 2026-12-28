//! Reading pictures from files.

use std::io::Cursor;

use polaris_badge::Pixel;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use crate::picture::Picture;

/// Why there is no picture.
#[derive(Debug, thiserror::Error)]
pub enum NotAPicture {
    /// It is of no kind that is read here.
    #[error("it is neither a PNG, a GIF nor a JPEG")]
    Unknown,
    /// It has another size than it may have.
    #[error("it is {0} by {1}")]
    Size(u32, u32),
    /// It cannot be read.
    #[error("it cannot be read: {0}")]
    Unreadable(String),
}

fn unreadable(error: impl std::fmt::Display) -> NotAPicture {
    NotAPicture::Unreadable(error.to_string())
}

/// What says whether a picture may have this size.
type Fits<'a> = &'a dyn Fn(u32, u32) -> bool;

/// Whether a picture of this size may be read. That is asked before anything of it is unpacked.
fn check((width, height): (u32, u32), fits: Fits<'_>) -> Result<(), NotAPicture> {
    let is_right = fits(width, height);
    is_right
        .then_some(())
        .ok_or(NotAPicture::Size(width, height))
}

impl Picture {
    /// Reads a PNG, a GIF or a JPEG of a size that it may have. Of one that moves it is the first picture.
    ///
    /// # Errors
    ///
    /// [`NotAPicture`] when it is none, or has another size.
    pub fn read(file: &[u8], fits: impl Fn(u32, u32) -> bool) -> Result<Self, NotAPicture> {
        Self::decode(file, &fits)
    }

    /// Reads one with at most this many points.
    pub(crate) fn read_small(file: &[u8], most: u64) -> Result<Self, NotAPicture> {
        let size = |width: u32, height: u32| u64::from(width).saturating_mul(height.into());
        Self::decode(file, &|width, height| size(width, height) <= most)
    }

    fn decode(file: &[u8], fits: Fits<'_>) -> Result<Self, NotAPicture> {
        match file {
            [0x89, b'P', b'N', b'G', ..] => png(file, fits),
            [b'G', b'I', b'F', b'8', ..] => gif(file, fits),
            [0xff, 0xd8, ..] => jpeg(file, fits),
            _ => Err(NotAPicture::Unknown),
        }
    }
}

fn png(file: &[u8], fits: Fits<'_>) -> Result<Picture, NotAPicture> {
    let mut decoder = png::Decoder::new(Cursor::new(file));
    decoder.set_transformations(
        png::Transformations::EXPAND | png::Transformations::ALPHA | png::Transformations::STRIP_16,
    );
    let mut reader = decoder.read_info().map_err(unreadable)?;
    let (width, height) = reader.info().size();
    check((width, height), fits)?;
    let length = reader.output_buffer_size();
    let mut bytes = vec![0; length.ok_or(NotAPicture::Size(width, height))?];
    let frame = reader.next_frame(&mut bytes).map_err(unreadable)?;
    let points = match frame.color_type {
        png::ColorType::GrayscaleAlpha => {
            points(&bytes, |[grey, opacity]| [grey, grey, grey, opacity])
        }
        _ => points(&bytes, |point: Pixel| point),
    };
    Ok(Picture {
        width,
        height,
        points,
    })
}

fn gif(file: &[u8], fits: Fits<'_>) -> Result<Picture, NotAPicture> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options.read_info(Cursor::new(file)).map_err(unreadable)?;
    let frame = decoder.next_frame_info().map_err(unreadable)?;
    let frame = frame.ok_or_else(|| unreadable("it is empty"))?;
    let (width, height) = (frame.width.into(), frame.height.into());
    check((width, height), fits)?;
    let mut bytes = vec![0; decoder.buffer_size()];
    decoder.read_into_buffer(&mut bytes).map_err(unreadable)?;
    Ok(Picture {
        width,
        height,
        points: points(&bytes, |point: Pixel| point),
    })
}

fn jpeg(file: &[u8], fits: Fits<'_>) -> Result<Picture, NotAPicture> {
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(file), options);
    decoder.decode_headers().map_err(unreadable)?;
    let info = decoder.info().ok_or_else(|| unreadable("it has no size"))?;
    let (width, height) = (info.width.into(), info.height.into());
    check((width, height), fits)?;
    let bytes = decoder.decode().map_err(unreadable)?;
    Ok(Picture {
        width,
        height,
        points: points(&bytes, |point: Pixel| point),
    })
}

/// Points, from the bytes each of them has.
fn points<const BYTES: usize>(bytes: &[u8], read: impl Fn([u8; BYTES]) -> Pixel) -> Vec<Pixel> {
    let (points, _) = bytes.as_chunks::<BYTES>();
    points.iter().copied().map(read).collect()
}
