//! Which ways furniture is drawn facing, which nothing but its drawings says.
//!
//! The drawings are the ones the clients fetch: a file for each piece, called after it, that holds a
//! description and the pictures. There are two forms of it, which are told apart by how they begin. Only
//! the description is read here.
//!
//! That takes a while, and so a thread of its own does it, the [`Studio`]. It is told of furniture when a
//! room opens and when somebody comes in who has some. Until it has looked, and for a piece whose drawing is
//! not there or says nothing, furniture is turned as if it could face any way.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::Builder;

use flate2::read::{DeflateDecoder, ZlibDecoder};
use polaris_game::furniture::{Facings, Mount};
use polaris_game::{Definition, Direction};
use serde::Deserialize;
use serde_json::Value;
use thiserror::Error;

/// How the newer form begins, which says how long its parts are.
const HAB: &[u8; 4] = b"HAB\0";

/// The endings the files have. The first that is there is read.
const ENDINGS: [&str; 2] = ["nitro", "hab"];

/// The most files there are in one of the older form.
const MOST_FILES: u16 = 64;

/// The longest name a piece can have to be looked for.
const LONGEST_NAME: usize = 200;

/// The size of the drawings that say which ways there are. A piece is drawn in smaller ones as well.
const SIZE: f64 = 64.0;

/// What is wrong with a drawing.
#[derive(Debug, Error)]
enum DrawingError {
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("it is longer than may be")]
    TooLong,
    #[error("it is not what it says it is")]
    Malformed,
    #[error("its description cannot be read: {0}")]
    Description(#[from] serde_json::Error),
}

/// Where the drawings are.
#[derive(Debug, Clone, Default)]
pub struct Drawings {
    /// The folder they are in, if there is any.
    pub folder: Option<PathBuf>,
    /// The longest one that is read, in bytes.
    pub longest: u64,
}

impl Drawings {
    /// Notes with a piece which ways it is drawn facing. That is done once for each.
    pub fn study(&self, definition: &Definition) {
        if is_unknown(definition) {
            let facings = Facings::new(self.look_up(&definition.name), None);
            definition.drawing.learn(facings);
        }
    }

    /// Looks into the drawing of the piece of furniture with this name.
    fn look_up(&self, name: &str) -> Vec<Direction> {
        let (Some(folder), Some(name)) = (&self.folder, file_name(name)) else {
            return Vec::new();
        };
        let mut files = ENDINGS
            .map(|ending| folder.join(format!("{name}.{ending}")))
            .into_iter();
        let Some(file) = files.find(|file| file.is_file()) else {
            return Vec::new();
        };
        match self.read(&file) {
            Ok(description) => description.as_ref().map(ways).unwrap_or_default(),
            Err(error) => {
                tracing::warn!(file = %file.display(), %error, "a drawing cannot be read");
                Vec::new()
            }
        }
    }

    fn read(&self, file: &Path) -> Result<Option<Value>, DrawingError> {
        if std::fs::metadata(file)?.len() > self.longest {
            return Err(DrawingError::TooLong);
        }
        description(&std::fs::read(file)?, self.longest)
    }
}

/// The thread that looks into drawings. It goes when it has nothing left to look at and the studio is gone.
#[derive(Debug)]
pub struct Studio {
    /// Where furniture goes that is to be looked at, if there are any drawings.
    waiting: Option<Sender<Arc<Definition>>>,
}

impl Studio {
    /// Opens one for these drawings.
    ///
    /// # Errors
    ///
    /// When the thread cannot be started.
    pub fn open(drawings: Drawings) -> std::io::Result<Self> {
        if drawings.folder.is_none() {
            return Ok(Self { waiting: None });
        }
        let (waiting, furniture) = channel::<Arc<Definition>>();
        Builder::new().name("studio".to_owned()).spawn(move || {
            for definition in furniture {
                drawings.study(&definition);
            }
        })?;
        Ok(Self {
            waiting: Some(waiting),
        })
    }

    /// Has the drawings of some furniture looked at that nobody has looked at yet.
    pub fn show<'a>(&self, furniture: impl IntoIterator<Item = &'a Arc<Definition>>) {
        let Some(waiting) = &self.waiting else {
            return;
        };
        let mut shown = HashSet::new();
        for definition in furniture {
            if is_unknown(definition)
                && shown.insert(definition.id)
                && waiting.send(Arc::clone(definition)).is_err()
            {
                tracing::error!("there is nobody in the studio");
                return;
            }
        }
    }
}

/// Whether there is something to find out about a piece.
fn is_unknown(definition: &Definition) -> bool {
    definition.mount == Mount::Floor && !definition.drawing.is_known()
}

/// What the file of a piece is called, but for its ending: its name without a colour. It is nothing for one
/// that could lead somewhere else.
fn file_name(name: &str) -> Option<&str> {
    let name = name.split('*').next().unwrap_or_default().trim();
    let is_plain =
        |sign: char| sign.is_ascii_alphanumeric() || matches!(sign, '_' | '.' | '@' | '-');
    let is_safe = (1..=LONGEST_NAME).contains(&name.len())
        && name.chars().all(is_plain)
        && !name.contains("..");
    is_safe.then_some(name)
}

/// The description in a drawing, if there is one. None of it may be longer than `longest` bytes.
fn description(file: &[u8], longest: u64) -> Result<Option<Value>, DrawingError> {
    let text = if let Some(rest) = file.strip_prefix(HAB) {
        newer(rest, longest)?
    } else {
        older(file, longest)?
    };
    let description = text.map(|text| serde_json::from_str(&String::from_utf8_lossy(&text)));
    Ok(description.transpose()?)
}

/// The first bytes of some, and those after them.
fn split(bytes: &[u8], at: usize) -> Result<(&[u8], &[u8]), DrawingError> {
    bytes.split_at_checked(at).ok_or(DrawingError::Malformed)
}

/// The first few bytes of some, which make up a number, and those after them.
fn number<const LENGTH: usize>(bytes: &[u8]) -> Result<([u8; LENGTH], &[u8]), DrawingError> {
    let (number, rest) = bytes.split_first_chunk().ok_or(DrawingError::Malformed)?;
    Ok((*number, rest))
}

/// The older form: how many files there are, and then each with its name and how long it is.
fn older(file: &[u8], longest: u64) -> Result<Option<Vec<u8>>, DrawingError> {
    let (count, mut rest) = number(file)?;
    let count = u16::from_be_bytes(count);
    if count > MOST_FILES {
        return Err(DrawingError::Malformed);
    }
    for _ in 0..count {
        let (length, after) = number(rest)?;
        let (name, after) = split(after, u16::from_be_bytes(length).into())?;
        let (length, after) = number(after)?;
        let length = usize::try_from(i32::from_be_bytes(length));
        let (packed, after) = split(after, length.map_err(|_| DrawingError::Malformed)?)?;
        if name.ends_with(b".json") {
            return unpack(ZlibDecoder::new(packed), longest).map(Some);
        }
        rest = after;
    }
    Ok(None)
}

/// What the newer form has for a list of its files.
#[derive(Debug, Deserialize)]
struct Index {
    format: String,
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
    compression: Option<String>,
}

impl IndexEntry {
    fn is_description(&self) -> bool {
        let ending = self.name.rsplit_once('.').map(|(_, ending)| ending);
        let ends_in = |other: &str| ending.is_some_and(|ending| ending.eq_ignore_ascii_case(other));
        let is_picture = self.mime_type.starts_with("image/")
            || ["png", "webp", "jpg", "jpeg", "gif"]
                .into_iter()
                .any(ends_in);
        let is_json = self.mime_type == "application/json" || ends_in("json");
        is_json && !is_picture
    }
}

/// The newer form: how long its parts are, a list of the files, and the files.
fn newer(file: &[u8], longest: u64) -> Result<Option<Vec<u8>>, DrawingError> {
    const VERSION: u16 = 1;
    let (version, rest) = number(file)?;
    let (_flags, rest) = split(rest, size_of::<u16>())?;
    let (index_length, rest) = number(rest)?;
    let (_whole_index_length, rest) = split(rest, size_of::<u32>())?;
    let (data_length, rest) = number(rest)?;
    if u16::from_le_bytes(version) != VERSION {
        return Err(DrawingError::Malformed);
    }
    let length = |bytes| usize::try_from(u32::from_le_bytes(bytes));
    let index_length = length(index_length).map_err(|_| DrawingError::TooLong)?;
    let data_length = length(data_length).map_err(|_| DrawingError::TooLong)?;

    let (index, rest) = split(rest, index_length)?;
    let (data, _) = split(rest, data_length)?;
    let index: Index = serde_json::from_slice(&unpack(ZlibDecoder::new(index), longest)?)?;
    if index.format != "hab" {
        return Err(DrawingError::Malformed);
    }
    let Some(entry) = index.entries.iter().find(|entry| entry.is_description()) else {
        return Ok(None);
    };
    let (_, from) = split(data, entry.offset)?;
    let (stored, _) = split(from, entry.stored_length)?;
    match entry.compression.as_deref() {
        None | Some("none") => Ok(stored.to_vec()),
        Some("deflate") => unpack(ZlibDecoder::new(stored), longest)
            .or_else(|_| unpack(DeflateDecoder::new(stored), longest)),
        Some(_) => Err(DrawingError::Malformed),
    }
    .map(Some)
}

fn unpack(packed: impl Read, longest: u64) -> Result<Vec<u8>, DrawingError> {
    let mut bytes = Vec::new();
    let length = packed
        .take(longest.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if u64::try_from(length).is_ok_and(|length| length <= longest) {
        Ok(bytes)
    } else {
        Err(DrawingError::TooLong)
    }
}

/// The ways a piece is drawn facing, by its description, in the order of their numbers. They are what it
/// says itself, or else those there are drawings for.
#[must_use]
pub fn ways(description: &Value) -> Vec<Direction> {
    let said = description
        .get("logic")
        .and_then(|logic| logic.get("model")?.get("directions")?.as_array());
    let said = said.into_iter().flatten().filter_map(way);
    let mut ways: Vec<Direction> = said.collect();
    if ways.is_empty() {
        ways = drawn(description);
    }
    ways.sort_unstable_by_key(|way| way.rotation());
    ways.dedup();
    ways
}

/// A number, or a text that is one.
fn read_number(value: &Value) -> Option<f64> {
    let number = value
        .as_f64()
        .or_else(|| value.as_str()?.trim().parse().ok())?;
    number.is_finite().then_some(number)
}

/// The way that is this many degrees round, beginning in the north.
fn way(degrees: &Value) -> Option<Direction> {
    let degrees = read_number(degrees.get("id").unwrap_or(degrees))?;
    let eighths = (degrees / 45.0 + 0.5).floor().rem_euclid(8.0);
    let mut ways = Direction::ALL.into_iter();
    ways.find(|way| f64::from(way.rotation()).total_cmp(&eighths).is_eq())
}

/// The ways there are drawings for, in the first lot of the right size that says so.
fn drawn(description: &Value) -> Vec<Direction> {
    let lots: Vec<&Value> = match description.get("visualizations") {
        Some(Value::Array(lots)) => lots.iter().collect(),
        Some(Value::Object(lots)) => lots.values().collect(),
        _ => Vec::new(),
    };
    let is_right = |lot: &Value| {
        let size = lot.get("size").and_then(read_number);
        size.is_some_and(|size| size.trunc().total_cmp(&SIZE).is_eq())
    };
    let mut lots = lots.into_iter().filter(|lot| is_right(lot));
    let ways = lots.find_map(|lot| lot.get("directions")?.as_object());
    let numbers = ways.into_iter().flat_map(serde_json::Map::keys);
    numbers
        .filter_map(|number| {
            let number: u8 = number.trim().parse().ok()?;
            let mut ways = Direction::ALL.into_iter();
            ways.find(|way| way.rotation() == number)
        })
        .collect()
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

    #[test]
    fn a_description_is_found_among_the_files_of_the_older_form() {
        let file = old_file(&[("chair.png", b"picture"), ("chair.json", CHAIR)]);
        let description = description(&file, LONGEST).unwrap().unwrap();
        assert_eq!(ways(&description), [Direction::East, Direction::South]);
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
            assert_eq!(ways(&description.unwrap().unwrap()).len(), 2);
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

    #[test]
    fn a_name_that_leads_somewhere_else_is_not_looked_for() {
        assert_eq!(file_name(" chair_plasto*3"), Some("chair_plasto"));
        for name in ["", "*2", "../chair", "a/b", "a\\b", "a..b", "è"] {
            assert_eq!(file_name(name), None, "{name}");
        }
    }
}
