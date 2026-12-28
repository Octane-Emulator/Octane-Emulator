//! Pictures: reading the ones clients send, and putting them where web pages find them.

use std::fs::{self, File};
use std::io::{BufWriter, Cursor};
use std::path::Path;

use png::{BitDepth, ColorType, Decoder, Encoder, Limits, Transformations};

/// How wide and how high a photo is.
pub const PHOTO: u32 = 320;
/// How wide and how high a picture for the navigator may be.
pub const MOST_THUMBNAIL: u32 = 640;

/// How much memory it may take to read one.
const MOST_MEMORY: usize = 16 * 1024 * 1024;

/// Why there is no picture.
#[derive(Debug, thiserror::Error)]
pub enum PictureError {
    /// It cannot be read.
    #[error("it cannot be read: {0}")]
    Unreadable(#[from] png::DecodingError),
    /// It has another size than it may have.
    #[error("it is {0} by {1}")]
    Size(u32, u32),
    /// The hotel does not say where it is to go.
    #[error("the setting for its folder is empty")]
    NoFolder,
    /// It cannot be put there.
    #[error("it cannot be written: {0}")]
    Unwritten(#[from] std::io::Error),
    /// It cannot be made into a file.
    #[error("it cannot be written: {0}")]
    Unwritable(#[from] png::EncodingError),
}

/// A picture: the red, green, blue and opacity of each point, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// How wide it is.
    pub width: u32,
    /// How high.
    pub height: u32,
    /// Its points.
    pub points: Vec<[u8; 4]>,
}

impl Picture {
    /// Reads a picture whose size is to be like this. That is looked at before anything of it is unpacked.
    ///
    /// # Errors
    ///
    /// [`PictureError`] when it is not, or cannot be read.
    pub fn read(sent: &[u8], fits: impl FnOnce(u32, u32) -> bool) -> Result<Self, PictureError> {
        let mut decoder =
            Decoder::new_with_limits(Cursor::new(sent), Limits { bytes: MOST_MEMORY });
        decoder.set_transformations(
            Transformations::EXPAND | Transformations::ALPHA | Transformations::STRIP_16,
        );
        let mut reader = decoder.read_info()?;
        let (width, height) = reader.info().size();
        if !fits(width, height) {
            return Err(PictureError::Size(width, height));
        }
        let too_large = || PictureError::Size(width, height);
        let mut bytes = vec![0; reader.output_buffer_size().ok_or_else(too_large)?];
        let frame = reader.next_frame(&mut bytes)?;
        let points = match frame.color_type {
            ColorType::GrayscaleAlpha => {
                pixels(&bytes, |[grey, opacity]| [grey, grey, grey, opacity])
            }
            _ => pixels(&bytes, |point: [u8; 4]| point),
        };
        Ok(Self {
            width,
            height,
            points,
        })
    }

    /// The same at half its size, with every other point of it.
    #[must_use]
    pub fn halved(&self) -> Self {
        let (width, height) = (
            self.width.div_euclid(2).max(1),
            self.height.div_euclid(2).max(1),
        );
        let row = usize::try_from(self.width).unwrap_or(usize::MAX).max(1);
        let rows = self.points.chunks(row).skip(1).step_by(2);
        let points = rows.flat_map(|row| row.iter().skip(1).step_by(2).copied().map(redrawn));
        Self {
            width,
            height,
            points: points.collect(),
        }
    }

    fn write(&self, file: &Path) -> Result<(), PictureError> {
        let mut encoder =
            Encoder::new(BufWriter::new(File::create(file)?), self.width, self.height);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(self.points.as_flattened())?;
        writer.finish()?;
        Ok(())
    }
}

/// A point as it is once the emulator has drawn it on an empty picture. It keeps colours multiplied by how opaque they are
/// then, so those of a point one can see through come out a little different.
fn redrawn([red, green, blue, opacity]: [u8; 4]) -> [u8; 4] {
    let whole = u32::from(opacity);
    if whole == 0 {
        return [0; 4];
    }
    let [red, green, blue] = [red, green, blue].map(|colour| {
        let part = (u32::from(colour) * whole + 127).div_euclid(255);
        let colour = (part * 255 + whole.div_euclid(2)).div_euclid(whole);
        u8::try_from(colour).unwrap_or(u8::MAX)
    });
    [red, green, blue, opacity]
}

/// Points, from the bytes each of them has.
fn pixels<const BYTES: usize>(bytes: &[u8], read: impl Fn([u8; BYTES]) -> [u8; 4]) -> Vec<[u8; 4]> {
    let (points, _) = bytes.as_chunks::<BYTES>();
    points.iter().copied().map(read).collect()
}

/// Puts a photo in a folder, with a small one beside it, and says what its file is called.
///
/// # Errors
///
/// [`PictureError`] when it cannot be put there.
pub fn keep_photo(
    (photo, small): (&Picture, &Picture),
    folder: &str,
    name: &str,
) -> Result<String, PictureError> {
    let folder = made(folder)?;
    let file = format!("{name}.png");
    photo.write(&folder.join(&file))?;
    small.write(&folder.join(format!("{name}_small.png")))?;
    Ok(file)
}

/// Puts the picture of a room where the navigator looks for it.
///
/// # Errors
///
/// [`PictureError`] when it cannot be put there.
pub fn keep_thumbnail(picture: &Picture, folder: &str, room: i32) -> Result<(), PictureError> {
    picture.write(&made(folder)?.join(format!("{room}.png")))
}

/// A folder, which is made if there is none.
fn made(folder: &str) -> Result<&Path, PictureError> {
    if folder.trim().is_empty() {
        return Err(PictureError::NoFolder);
    }
    let folder = Path::new(folder);
    fs::create_dir_all(folder)?;
    Ok(folder)
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "these are tests")]
mod tests {
    use super::{Picture, PictureError};

    fn chequered(width: u32, height: u32) -> Picture {
        let points = (0..height).flat_map(|y| {
            (0..width).map(move |x| [x.to_le_bytes(), y.to_le_bytes()].map(|[at, ..]| at))
        });
        Picture {
            width,
            height,
            points: points.map(|[x, y]| [x, y, 9, 255]).collect(),
        }
    }

    #[test]
    fn a_picture_is_read_as_it_was_written() {
        let file = std::env::temp_dir().join(format!("polaris-picture-{}.png", std::process::id()));
        let picture = chequered(5, 4);
        picture.write(&file).unwrap();
        let sent = std::fs::read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(Picture::read(&sent, |_, _| true).unwrap(), picture);
        let refused = Picture::read(&sent, |width, _| width == 320);
        assert!(matches!(refused, Err(PictureError::Size(5, 4))));
        assert!(Picture::read(sent.get(..40).unwrap(), |_, _| true).is_err());
        assert!(Picture::read(b"\x89PNG", |_, _| true).is_err());
    }

    #[test]
    fn half_of_a_picture_has_every_other_point() {
        let half = chequered(4, 4).halved();
        assert_eq!((half.width, half.height), (2, 2));
        let points = [[1, 1], [3, 1], [1, 3], [3, 3]].map(|[x, y]| [x, y, 9, 255]);
        assert_eq!(half.points, points);
    }
}
