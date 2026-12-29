//! What the files say of one piece, for staff who look at it.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use super::jsonc::{self, Unreadable};
use super::reader::{self, SECTIONS, small, without_colour};
use super::source::Source;
use super::tree::{Tree, quote};

/// Everything in the files, by name and by number, as it is written there.
#[derive(Debug, Default)]
struct Pieces {
    source: PathBuf,
    /// Something that is other when a file is.
    mark: i64,
    by_number: HashMap<i32, Arc<str>>,
    by_name: HashMap<String, Arc<str>>,
}

/// The same, kept for as long as the files are as they were.
#[derive(Debug, Clone, Default)]
pub struct Index(Arc<Mutex<Option<Arc<Pieces>>>>);

/// What was found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lookup {
    /// What the files say of a piece, or `{}`.
    pub piece: String,
    /// How it was found, or why not.
    pub how: String,
}

/// Looks for a piece by its name in the database, by that without its colour, and then by its number.
#[must_use]
pub fn look_up(source: &Source, index: &Index, item: i32, classname: Option<&str>) -> Lookup {
    let how = |reason| told(source, item, classname, reason);
    let Some(path) = source.found() else {
        return Lookup {
            piece: "{}".to_owned(),
            how: how("source_missing"),
        };
    };
    let pieces = index.pieces(path);
    let name = classname.and_then(small);
    let plain = classname.and_then(without_colour);
    let by_name = |name: &Option<String>| pieces.by_name.get(name.as_ref()?);
    let found = by_name(&name)
        .map(|piece| (piece, "matched_classname"))
        .or_else(|| by_name(&plain).map(|piece| (piece, "matched_classname_stripped")))
        .or_else(|| {
            pieces
                .by_number
                .get(&item)
                .map(|piece| (piece, "matched_id"))
        });
    if let Some((piece, reason)) = found {
        return Lookup {
            piece: piece.to_string(),
            how: how(reason),
        };
    }
    let is_empty = pieces.by_name.is_empty() && pieces.by_number.is_empty();
    Lookup {
        piece: "{}".to_owned(),
        how: how(if is_empty {
            "manifest_empty"
        } else {
            "not_found"
        }),
    }
}

fn told(source: &Source, item: i32, classname: Option<&str>, reason: &str) -> String {
    let path = source.path.as_ref();
    let path = path.map(|path| path.to_string_lossy().into_owned());
    let mut told = format!("{{\"reason\":\"{reason}\",\"itemId\":{item},\"classname\":");
    // Writing into a text cannot fail.
    let _ = quote(classname.unwrap_or_default(), &mut told);
    told.push_str(",\"sourcePath\":");
    let _ = quote(&path.unwrap_or_default(), &mut told);
    let _ = write!(
        told,
        ",\"sourceDirectory\":{},\"sourceStatus\":\"{}\",\"message\":",
        source.is_folder,
        source.status.name()
    );
    let _ = quote(&source.message, &mut told);
    told.push('}');
    told
}

impl Index {
    fn pieces(&self, source: &Path) -> Arc<Pieces> {
        let mark = mark_of(source);
        let source = reader::plain(source);
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pieces) = kept.as_ref()
            && pieces.source == source
            && pieces.mark == mark
        {
            return Arc::clone(pieces);
        }
        let pieces = Arc::new(Pieces::read(source, mark));
        *kept = Some(Arc::clone(&pieces));
        pieces
    }
}

impl Pieces {
    fn read(source: PathBuf, mark: i64) -> Self {
        let look = |file: &Path| Ok(Some(std::fs::read_to_string(file)?));
        let files = if source.is_dir() {
            reader::files_in(&source, look)
        } else {
            vec![source.clone()]
        };
        let mut pieces = Self {
            source,
            mark,
            ..Self::default()
        };
        for file in files.iter().filter(|file| jsonc::is_supported(file)) {
            if let Err(error) = pieces.add(file) {
                tracing::warn!(file = %file.display(), %error, "a file about furniture is not read to its end");
            }
        }
        pieces
    }

    fn add(&mut self, file: &Path) -> Result<(), Unreadable> {
        let file = jsonc::read(&std::fs::read_to_string(file)?)?;
        for (section, _) in SECTIONS {
            for piece in reader::furniture_in(&file, section)? {
                let fields = piece.fields().ok_or(Unreadable::Odd("furnitype"))?;
                let written: Arc<str> = piece.to_string().into();
                if let Some(id) = fields.get("id") {
                    let id = id.whole().ok_or(Unreadable::Odd("id"))?;
                    self.by_number.insert(id, Arc::clone(&written));
                }
                if let Some(name) = fields.get("classname") {
                    let name = Tree::text(name).ok_or(Unreadable::Odd("classname"))?;
                    if let Some(name) = small(&name) {
                        self.by_name.insert(name, written);
                    }
                }
            }
        }
        Ok(())
    }
}

/// Something that is other when a file is.
pub(super) fn mark_of(source: &Path) -> i64 {
    fn add(place: &Path, mark: &mut i64) {
        let Ok(about) = std::fs::metadata(place) else {
            return;
        };
        if about.is_dir() {
            let inside = std::fs::read_dir(place).into_iter().flatten().flatten();
            let mut inside: Vec<PathBuf> = inside.map(|file| file.path()).collect();
            inside.sort_unstable();
            for file in inside {
                add(&file, mark);
            }
            return;
        }
        let written = about
            .modified()
            .ok()
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok());
        let written = written.map_or(0, |since| i64::try_from(since.as_nanos()).unwrap_or(0));
        let length = i64::try_from(about.len()).unwrap_or(0);
        *mark = mark
            .wrapping_mul(31)
            .wrapping_add(written)
            .wrapping_mul(31)
            .wrapping_add(length);
    }
    let mut mark = 17;
    add(source, &mut mark);
    mark
}
