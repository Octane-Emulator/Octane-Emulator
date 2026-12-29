//! Putting pictures where web pages find them.

use std::fs::{self, File};
use std::io::BufWriter;
use std::path::Path;

use png::{BitDepth, ColorType, Encoder};
pub use polaris_photo::{NotAPicture, Picture};

/// How wide and how high a photo is.
pub const PHOTO: u32 = 320;
/// How wide and how high a small one is that the hotel makes, and a picture for the navigator.
pub const SMALL: u32 = 110;
/// How wide and how high a picture for the navigator may be that a client has made.
pub const MOST_THUMBNAIL: u32 = 640;

/// Why there is no picture.
#[derive(Debug, thiserror::Error)]
pub enum PictureError {
    /// It cannot be read, or has another size than it may have.
    #[error(transparent)]
    Unreadable(#[from] NotAPicture),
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

pub(crate) fn write(picture: &Picture, file: &Path) -> Result<(), PictureError> {
    let file = BufWriter::new(File::create(file)?);
    let mut encoder = Encoder::new(file, picture.width, picture.height);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(picture.points.as_flattened())?;
    writer.finish()?;
    Ok(())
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
    write(photo, &folder.join(&file))?;
    write(small, &folder.join(format!("{name}_small.png")))?;
    Ok(file)
}

/// Puts the picture of a room where the navigator looks for it.
///
/// # Errors
///
/// [`PictureError`] when it cannot be put there.
pub fn keep_thumbnail(picture: &Picture, folder: &str, room: i32) -> Result<(), PictureError> {
    write(picture, &made(folder)?.join(format!("{room}.png")))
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
    use super::{NotAPicture, Picture, write};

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
        write(&picture, &file).unwrap();
        let sent = std::fs::read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(Picture::read(&sent, |_, _| true).unwrap(), picture);
        let refused = Picture::read(&sent, |width, _| width == 320);
        assert!(matches!(refused, Err(NotAPicture::Size(5, 4))));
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
