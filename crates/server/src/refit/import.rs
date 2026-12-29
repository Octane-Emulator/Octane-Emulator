//! What the real hotel calls furniture, which is fetched there when staff ask.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::gamedata::tree::{Fields, Tree};
use crate::soundboard::trim;

/// The longest file that is fetched, in bytes.
const LONGEST: u64 = 64 * 1024 * 1024;
/// How long that may take.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug)]
struct Fetched {
    address: String,
    at: Instant,
    file: Arc<Fields>,
}

/// What was fetched last.
#[derive(Debug, Clone, Default)]
pub struct Imports(Arc<Mutex<Option<Fetched>>>);

/// What came of looking for a piece.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Import {
    /// Its name, and what is said of it.
    Found(String, String),
    /// It is not there.
    NotFound,
    /// Nothing could be fetched.
    Nothing,
    /// The file is not as it should be, and nobody hears anything.
    Odd,
}

/// Whether something can be fetched there.
#[must_use]
pub fn is_address(address: &str) -> bool {
    address.starts_with("http://") || address.starts_with("https://")
}

impl Imports {
    /// Looks for a piece, in what was fetched before if that is not older than `keeps`. This takes a while.
    #[must_use]
    pub fn find(&self, address: &str, keeps: Duration, classname: &str) -> Import {
        let Some(file) = self.file(address, keeps) else {
            return Import::Nothing;
        };
        look_in(&file, classname).unwrap_or(Import::Odd)
    }

    fn file(&self, address: &str, keeps: Duration) -> Option<Arc<Fields>> {
        let now = Instant::now();
        let older = {
            let kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(kept) = kept.as_ref()
                && kept.address == address
                && kept.at.elapsed() < keeps
            {
                return Some(Arc::clone(&kept.file));
            }
            kept.as_ref().map(|kept| Arc::clone(&kept.file))
        };
        let text = match crate::gamedata::get(address, PATIENCE, LONGEST) {
            Ok(text) => text.unwrap_or_default(),
            Err(error) => {
                tracing::warn!(address, %error, "the names of the real hotel cannot be fetched");
                return older;
            }
        };
        let text = String::from_utf8_lossy(&text);
        let Ok(Tree::Fields(file)) = Tree::read(&text) else {
            tracing::warn!(address, "the names of the real hotel cannot be read");
            return older;
        };
        let file = Arc::new(file);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Fetched {
            address: address.to_owned(),
            at: now,
            file: Arc::clone(&file),
        });
        Some(file)
    }
}

/// Looks for a piece. Nothing when what is before it is not as it should be.
fn look_in(file: &Fields, classname: &str) -> Option<Import> {
    let wanted = trim(classname).to_lowercase();
    for section in ["roomitemtypes", "wallitemtypes"] {
        let section = file.get(section).and_then(Tree::fields);
        let all = section.and_then(|section| section.get("furnitype")?.list());
        for piece in all.into_iter().flatten().filter_map(Tree::fields) {
            let Some(name) = piece.get("classname") else {
                continue;
            };
            if trim(&name.text()?).to_lowercase() != wanted {
                continue;
            }
            let text = |name| match piece.get(name) {
                None | Some(Tree::Nothing) => Some(String::new()),
                Some(value) => value.text(),
            };
            return Some(Import::Found(text("name")?, text("description")?));
        }
    }
    Some(Import::NotFound)
}
