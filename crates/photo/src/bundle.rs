//! The files that clients fetch drawings in.
//!
//! There are two forms, which are told apart by how they begin. Both hold a description, which is JSON, and a sheet with
//! all pictures of it side by side.

use std::collections::HashSet;
use std::io::Read;

use flate2::read::{DeflateDecoder, ZlibDecoder};
use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;

/// How the newer form begins, which says how long its parts are.
const HAB: &[u8; 4] = b"HAB\0";

/// The most files there are in one of the older form.
const MOST_FILES: u16 = 64;

/// What is wrong with a bundle.
#[derive(Debug, Error)]
pub enum BundleError {
    /// It cannot be read.
    #[error(transparent)]
    Io(#[from] std::io::Error),
    /// Something in it is longer than it may be.
    #[error("it is longer than may be")]
    TooLong,
    /// Its parts are not where it says.
    #[error("it is not what it says it is")]
    Malformed,
    /// Its description is no JSON.
    #[error("its description cannot be read: {0}")]
    Description(#[from] serde_json::Error),
    /// It has none, or has its pictures one by one.
    #[error("it has no description with one sheet, and has to be converted first")]
    NoSheet,
    /// The sheet is no picture.
    #[error("its sheet cannot be read: {0}")]
    Sheet(#[from] crate::NotAPicture),
}

/// What is in a bundle.
#[derive(Debug)]
pub(crate) struct Bundle {
    /// What the bundle itself is called, if it says so.
    pub(crate) name: String,
    pub(crate) description: Value,
    /// The file with the pictures.
    pub(crate) sheet: Option<Vec<u8>>,
}

/// The description in a bundle, if there is one. None of it may be longer than `longest` bytes.
///
/// # Errors
///
/// [`BundleError`] when it cannot be read.
pub fn description(file: &[u8], longest: u64) -> Result<Option<Value>, BundleError> {
    let text = if let Some(rest) = file.strip_prefix(HAB) {
        let (index, data) = newer(rest, longest)?;
        let entry = index.entries.iter().find(|entry| entry.is_description());
        entry.map(|entry| entry.unpack(data, longest)).transpose()?
    } else {
        let mut text = None;
        for file in older(file)? {
            let (name, packed) = file?;
            if name.ends_with(b".json") {
                text = Some(unpack(ZlibDecoder::new(packed), longest)?);
                break;
            }
        }
        text
    };
    let description = text.map(|text| serde_json::from_str(&String::from_utf8_lossy(&text)));
    Ok(description.transpose()?)
}

/// All of a bundle. None of it may be longer than `longest` bytes.
pub(crate) fn open(file: &[u8], longest: u64) -> Result<Bundle, BundleError> {
    let (mut description, mut sheet) = (None, None);
    let mut name = String::new();
    if let Some(rest) = file.strip_prefix(HAB) {
        let (index, data) = newer(rest, longest)?;
        let mut names = HashSet::new();
        for entry in &index.entries {
            if !names.insert(&*entry.name) {
                return Err(BundleError::Malformed);
            }
            let bytes = entry.unpack(data, longest)?;
            if entry.is_picture() {
                if sheet.replace(bytes).is_some() {
                    return Err(BundleError::NoSheet);
                }
            } else if entry.is_description() && description.is_none() {
                description = Some(bytes);
            }
        }
        name = index.name.unwrap_or_default();
    } else {
        for file in older(file)? {
            let (name, packed) = file?;
            let bytes = unpack(ZlibDecoder::new(packed), longest)?;
            if name.ends_with(b".json") {
                description = Some(bytes);
            } else if !name.ends_with(b".atlas") && sheet.is_none() {
                sheet = Some(bytes);
            }
        }
    }
    let description = description.ok_or(BundleError::NoSheet)?;
    Ok(Bundle {
        name,
        description: serde_json::from_str(&String::from_utf8_lossy(&description))?,
        sheet,
    })
}

/// The first bytes of some, and those after them.
fn split(bytes: &[u8], at: usize) -> Result<(&[u8], &[u8]), BundleError> {
    bytes.split_at_checked(at).ok_or(BundleError::Malformed)
}

/// The first few bytes of some, which make up a number, and those after them.
fn number<const LENGTH: usize>(bytes: &[u8]) -> Result<([u8; LENGTH], &[u8]), BundleError> {
    let (number, rest) = bytes.split_first_chunk().ok_or(BundleError::Malformed)?;
    Ok((*number, rest))
}

/// The name of a file in one of the older form, and what is in it.
type Packed<'a> = (&'a [u8], &'a [u8]);

/// The older form: how many files there are, and then each with its name and how long it is.
fn older(
    file: &[u8],
) -> Result<impl Iterator<Item = Result<Packed<'_>, BundleError>>, BundleError> {
    let (count, mut rest) = number(file)?;
    let count = u16::from_be_bytes(count);
    if count > MOST_FILES {
        return Err(BundleError::Malformed);
    }
    let mut next = move || {
        let (length, after) = number(rest)?;
        let (name, after) = split(after, u16::from_be_bytes(length).into())?;
        let (length, after) = number(after)?;
        let length = usize::try_from(i32::from_be_bytes(length));
        let (packed, after) = split(after, length.map_err(|_| BundleError::Malformed)?)?;
        rest = after;
        Ok((name, packed))
    };
    Ok((0..count).map(move |_| next()))
}

/// What the newer form has for a list of its files.
#[derive(Debug, Deserialize)]
struct Index {
    format: String,
    name: Option<String>,
    entries: Vec<IndexEntry>,
}

/// A file on that list.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct IndexEntry {
    name: String,
    #[serde(default)]
    mime_type: String,
    offset: usize,
    stored_length: usize,
    original_length: Option<usize>,
    compression: Option<String>,
}

impl IndexEntry {
    fn ends_in(&self, endings: &[&str]) -> bool {
        let ending = self.name.rsplit_once('.').map(|(_, ending)| ending);
        ending.is_some_and(|ending| {
            endings
                .iter()
                .any(|other| ending.eq_ignore_ascii_case(other))
        })
    }

    fn is_picture(&self) -> bool {
        self.mime_type.starts_with("image/") || self.ends_in(&["png", "webp", "jpg", "jpeg", "gif"])
    }

    fn is_description(&self) -> bool {
        let is_json = self.mime_type == "application/json" || self.ends_in(&["json"]);
        is_json && !self.is_picture()
    }

    fn unpack(&self, data: &[u8], longest: u64) -> Result<Vec<u8>, BundleError> {
        let (_, from) = split(data, self.offset)?;
        let (stored, _) = split(from, self.stored_length)?;
        let bytes = match self.compression.as_deref() {
            None | Some("none") => stored.to_vec(),
            Some("deflate") => unpack(ZlibDecoder::new(stored), longest)
                .or_else(|_| unpack(DeflateDecoder::new(stored), longest))?,
            Some(_) => return Err(BundleError::Malformed),
        };
        let is_whole = self
            .original_length
            .is_none_or(|length| length == bytes.len());
        is_whole.then_some(bytes).ok_or(BundleError::Malformed)
    }
}

/// The newer form: how long its parts are, a list of the files, and the files.
fn newer(file: &[u8], longest: u64) -> Result<(Index, &[u8]), BundleError> {
    const VERSION: u16 = 1;
    let (version, rest) = number(file)?;
    let (_flags, rest) = split(rest, size_of::<u16>())?;
    let (index_length, rest) = number(rest)?;
    let (_whole_index_length, rest) = split(rest, size_of::<u32>())?;
    let (data_length, rest) = number(rest)?;
    if u16::from_le_bytes(version) != VERSION {
        return Err(BundleError::Malformed);
    }
    let length = |bytes| usize::try_from(u32::from_le_bytes(bytes));
    let index_length = length(index_length).map_err(|_| BundleError::TooLong)?;
    let data_length = length(data_length).map_err(|_| BundleError::TooLong)?;

    let (index, rest) = split(rest, index_length)?;
    let (data, _) = split(rest, data_length)?;
    let index: Index = serde_json::from_slice(&unpack(ZlibDecoder::new(index), longest)?)?;
    if index.format == "hab" {
        Ok((index, data))
    } else {
        Err(BundleError::Malformed)
    }
}

/// What comes out of something packed, which may be `longest` bytes.
pub(crate) fn unpack(packed: impl Read, longest: u64) -> Result<Vec<u8>, BundleError> {
    let mut bytes = Vec::new();
    let length = packed
        .take(longest.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(length).is_ok_and(|length| length <= longest) {
        Ok(bytes)
    } else {
        Err(BundleError::TooLong)
    }
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "a test may fail that way")]
mod tests {
    use std::io::Write;

    use flate2::Compression;
    use flate2::write::{DeflateEncoder, ZlibEncoder};
    use serde_json::json;

    use super::*;

    const LONGEST: u64 = 10_000;

    fn zipped(bytes: &[u8]) -> Vec<u8> {
        let mut packed = ZlibEncoder::new(Vec::new(), Compression::fast());
        packed.write_all(bytes).unwrap();
        packed.finish().unwrap()
    }

    fn old_file(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut file = u16::try_from(files.len()).unwrap().to_be_bytes().to_vec();
        for (name, bytes) in files {
            let packed = zipped(bytes);
            file.extend(u16::try_from(name.len()).unwrap().to_be_bytes());
            file.extend(name.as_bytes());
            file.extend(u32::try_from(packed.len()).unwrap().to_be_bytes());
            file.extend(packed);
        }
        file
    }

    fn new_file(entries: &Value, data: &[u8]) -> Vec<u8> {
        let index = json!({ "format": "hab", "entries": entries }).to_string();
        let packed = zipped(index.as_bytes());
        let mut file = HAB.to_vec();
        file.extend([1, 0, 0, 0]);
        for length in [packed.len(), index.len(), data.len()] {
            file.extend(u32::try_from(length).unwrap().to_le_bytes());
        }
        file.extend(packed);
        file.extend(data);
        file
    }

    const CHAIR: &[u8] = br#"{"logic":{"model":{"directions":[90,180]}}}"#;

    fn chair() -> Value {
        serde_json::from_slice(CHAIR).unwrap()
    }

    #[test]
    fn a_description_is_found_among_the_files_of_the_older_form() {
        let file = old_file(&[("chair.png", b"picture"), ("chair.json", CHAIR)]);
        let description = description(&file, LONGEST).unwrap().unwrap();
        assert_eq!(description, chair());
        let none = super::description(&old_file(&[("chair.png", b"")]), LONGEST);
        assert!(none.unwrap().is_none());
    }

    #[test]
    fn a_description_is_found_among_those_of_the_newer_one_however_it_is_packed() {
        let mut raw = DeflateEncoder::new(Vec::new(), Compression::fast());
        raw.write_all(CHAIR).unwrap();
        for (compression, stored) in [
            ("none", CHAIR.to_vec()),
            ("deflate", zipped(CHAIR)),
            ("deflate", raw.finish().unwrap()),
        ] {
            let entries = json!([
                { "name": "a.png", "mimeType": "image/png", "offset": 0, "storedLength": 2 },
                { "name": "a.json", "offset": 2, "storedLength": stored.len(),
                  "compression": compression },
            ]);
            let data = [b"..", stored.as_slice()].concat();
            let description = description(&new_file(&entries, &data), LONGEST);
            assert_eq!(description.unwrap().unwrap(), chair());
        }
    }

    #[test]
    fn a_file_that_ends_too_soon_or_unpacks_to_too_much_is_not_read() {
        let file = old_file(&[("chair.json", CHAIR)]);
        for length in 0..file.len() {
            let start = file.get(..length).unwrap_or_default();
            assert!(description(start, LONGEST).is_err(), "{length}");
        }
        assert!(description(&file, 10).is_err());
        let entries = json!([{ "name": "a.json", "offset": 5, "storedLength": 9 }]);
        assert!(description(&new_file(&entries, b"short"), LONGEST).is_err());
    }
}
