//! What the client knows of furniture: what people call it, how large it is and which way it faces. That is in files the
//! client fetches, `FurnitureData.json` or a folder with several, which the hotel reads as well and staff may change.

mod backup;
pub(crate) mod download;
mod entry;
pub mod jsonc;
mod lookup;
pub mod names;
pub mod packet;
pub mod reader;
pub(crate) mod source;
mod spot;
pub mod tree;
mod watch;
pub mod writer;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

pub use download::{Downloads, is_fetched};
pub use entry::{Piece, written_out};
pub use lookup::{Index, Lookup, look_up};
pub use names::Names;
pub use source::{Source, Status, find};
pub(crate) use watch::Watcher;
pub use writer::{Added, Guard, Reverted, Unwritten, Writer};

pub(crate) use download::get;

pub(crate) use self::reader::small;
use self::reader::{Reading, without_colour};
use crate::house::Settings;

/// The longest file that is read as the hotel opens and after a change, in bytes.
pub const LONGEST: u64 = 64 * 1024 * 1024;

/// What the files say, as the hotel needs it.
#[derive(Debug, Clone, Default)]
pub struct Learned {
    /// What people call furniture.
    pub names: Arc<Names>,
    /// Which way what stands usually faces.
    pub ways: HashMap<String, i32>,
    /// Which clothing is in what.
    pub clothing: Vec<(String, String)>,
    /// The colour of what has one, by its name in small letters.
    pub colours: Arc<HashMap<String, [u8; 3]>>,
}

impl Learned {
    /// Reads all of it.
    #[must_use]
    pub fn read(source: &Path) -> Self {
        reader::read(source, LONGEST).into()
    }
}

impl From<Reading> for Learned {
    fn from(reading: Reading) -> Self {
        Self {
            names: Arc::new(Names::new(&reading.entries)),
            ways: reading.ways,
            clothing: reading.clothing,
            colours: Arc::new(reading.colours),
        }
    }
}

/// What the hotel knows of the files as it opens.
#[derive(Debug, Clone, Default)]
pub struct Gamedata {
    /// Where they are, if that is known. It stays that way for as long as the hotel is open.
    pub source: Option<PathBuf>,
    /// What was fetched.
    pub downloads: Downloads,
    /// What is in them.
    pub learned: Learned,
}

impl Gamedata {
    /// Looks for them and reads them, which takes a while.
    #[must_use]
    pub fn open(care: &GamedataCare) -> Self {
        let downloads = Downloads::default();
        let found = find(care, &downloads);
        let source = found.found().map(Path::to_owned);
        let learned = source.as_deref().map(Learned::read).unwrap_or_default();
        if source.is_some() {
            tracing::info!(
                names = learned.names.len(),
                from = found.message,
                "the hotel knows what clients call furniture"
            );
        } else {
            tracing::warn!(
                status = found.status.name(),
                why = found.message,
                "it is not known what clients call furniture, which goes by the names in the database"
            );
        }
        Self {
            source,
            downloads,
            learned,
        }
    }
}

/// Which way each piece usually faces, for whoever looks into drawings. What is learnt later is known to all who share it.
#[derive(Debug, Clone, Default)]
pub struct Usual(Arc<RwLock<HashMap<String, i32>>>);

impl Usual {
    /// It is this from now on.
    pub fn learn(&self, ways: HashMap<String, i32>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = ways;
    }

    /// Which way a piece does, by its number.
    #[must_use]
    pub fn of(&self, classname: &str) -> Option<i32> {
        let ways = self.0.read().unwrap_or_else(PoisonError::into_inner);
        ways.get(&without_colour(classname)?).copied()
    }
}

/// How the hotel is set to deal with it.
#[derive(Debug, Clone, PartialEq)]
pub struct GamedataCare {
    /// The settings of the client, which say where it is.
    pub renderer: String,
    /// The folder of the client's assets.
    pub assets: String,
    /// Where it is if neither says so: a file, a folder or an address.
    pub path: String,
    /// Whether people are told of furniture by the name the client knows.
    pub gives_names: bool,
    /// The longest file that is changed, in bytes.
    pub longest: u64,
    /// Whether the hotel notices when somebody changes the files.
    pub is_watched: bool,
    /// How long it waits for more after a change.
    pub settles_in: Duration,
    /// How long it is quiet between two times of telling people.
    pub quiet: Duration,
    /// How many pieces people are told of one by one. Of more they fetch everything again.
    pub most_told: usize,
    /// How many files as they were are kept.
    pub kept: usize,
    /// How much of a file may be gone at once.
    pub guard: Guard,
    /// The folder that new furniture goes into.
    pub tier: String,
    /// Where the names of the real hotel are fetched.
    pub import: String,
    /// How long those are kept.
    pub import_keeps: Duration,
}

impl GamedataCare {
    /// What the settings say of it.
    #[must_use]
    pub fn read(settings: &Settings) -> Self {
        let millis = Duration::from_millis;
        // Of these two only the word counts, as in the emulator.
        let is_true = |text: String| text.trim().eq_ignore_ascii_case("true");
        Self {
            renderer: settings.text("furni.editor.renderer.config.path", ""),
            assets: settings.text("furni.editor.asset.base.path", ""),
            path: settings.text("items.furnidata.path", ""),
            gives_names: is_true(settings.text("items.furnidata.names.enabled", "true")),
            longest: settings.number("items.furnidata.max.bytes", LONGEST),
            is_watched: is_true(settings.text("items.furnidata.watch.enabled", "true")),
            settles_in: millis(settings.number("items.furnidata.watch.debounce.ms", 750)),
            quiet: millis(settings.number("items.furnidata.watch.min.interval.ms", 5000)),
            most_told: settings.number("items.furnidata.delta.cap", 500),
            kept: settings
                .number("items.furnidata.edit.backup.keep", 3_usize)
                .max(1),
            guard: Guard {
                most: settings.number("items.furnidata.edit.guard.max_removed", 50),
                percent: settings.number("items.furnidata.edit.guard.max_removed_percent", 1.0),
                is_off: settings.flag("items.furnidata.edit.guard.force", false),
            },
            tier: settings.text("items.furnidata.create_tier", "custom"),
            import: settings.text(
                "furni.editor.import.url",
                "https://www.habbo.it/gamedata/furnidata_json/1",
            ),
            import_keeps: millis(settings.number("furni.editor.import.cache.ms", 600_000)),
        }
    }

    /// Whoever writes in the files that are at this place.
    #[must_use]
    pub fn writer(&self, source: PathBuf) -> Writer {
        Writer {
            source,
            longest: self.longest,
            kept: self.kept,
            guard: self.guard,
        }
    }
}
