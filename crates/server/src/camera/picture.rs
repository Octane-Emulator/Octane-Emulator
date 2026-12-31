//! Putting pictures where web pages find them.

use std::fs::{self, File};
use std::io::{BufWriter, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

pub use octane_photo::{NotAPicture, Picture};
use png::{BitDepth, ColorType, Encoder};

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

/// Writes a picture beside where it is to be, and puts it there once it is whole. So nobody is ever given half of one, and two
/// that are written at once are not mixed up.
pub(crate) fn write(picture: &Picture, file: &Path) -> Result<(), PictureError> {
    static WRITTEN: AtomicU64 = AtomicU64::new(0);
    let number = WRITTEN.fetch_add(1, Ordering::Relaxed);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let aside = file.with_file_name(format!(".{name}.{}-{number}.tmp", std::process::id()));
    let done = write_to(picture, &aside).and_then(|()| Ok(fs::rename(&aside, file)?));
    if done.is_err() {
        // There may be nothing to take away.
        let _ = fs::remove_file(&aside);
    }
    done
}

fn write_to(picture: &Picture, file: &Path) -> Result<(), PictureError> {
    let mut file = BufWriter::new(File::create(file)?);
    let mut encoder = Encoder::new(&mut file, picture.width, picture.height);
    encoder.set_color(ColorType::Rgba);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(picture.points.as_flattened())?;
    writer.finish()?;
    Ok(file.flush()?)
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
        let file = std::env::temp_dir().join(format!("octane-picture-{}.png", std::process::id()));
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
    fn nobody_is_given_half_of_a_picture() {
        let folder = std::env::temp_dir().join(format!("octane-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("1.png");
        write(&chequered(5, 4), &file).unwrap();
        // Somebody who reads the one that was there goes on with that.
        let mut reader = std::fs::File::open(&file).unwrap();
        write(&chequered(7, 7), &file).unwrap();
        let mut sent = Vec::new();
        std::io::Read::read_to_end(&mut reader, &mut sent).unwrap();
        assert_eq!(Picture::read(&sent, |_, _| true).unwrap(), chequered(5, 4));
        let now = std::fs::read(&file).unwrap();
        assert_eq!(Picture::read(&now, |_, _| true).unwrap(), chequered(7, 7));
        // Nothing is left beside it, nor of one that cannot be put there.
        std::fs::create_dir(folder.join("2.png")).unwrap();
        assert!(write(&chequered(5, 4), &folder.join("2.png")).is_err());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn half_of_a_picture_has_every_other_point() {
        let half = chequered(4, 4).halved();
        assert_eq!((half.width, half.height), (2, 2));
        let points = [[1, 1], [3, 1], [1, 3], [3, 3]].map(|[x, y]| [x, y, 9, 255]);
        assert_eq!(half.points, points);
    }
}
