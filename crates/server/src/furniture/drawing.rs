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
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::thread::Builder;

use polaris_game::furniture::{Facings, Mount};
use polaris_game::{Definition, Direction};
use polaris_photo::bundle::{BundleError, description};
use serde_json::Value;

use crate::gamedata::Usual;

/// The endings the files have. The first that is there is read.
const ENDINGS: [&str; 2] = ["nitro", "hab"];

/// The longest name a piece can have to be looked for.
const LONGEST_NAME: usize = 200;

/// The size of the drawings that say which ways there are. A piece is drawn in smaller ones as well.
const SIZE: f64 = 64.0;

/// Where the drawings are.
#[derive(Debug, Clone, Default)]
pub struct Drawings {
    /// The folder they are in, if there is any.
    pub folder: Option<PathBuf>,
    /// The longest one that is read, in bytes.
    pub longest: u64,
    /// Which way each piece usually faces.
    pub usual: Usual,
}

impl Drawings {
    /// Notes with a piece which ways it is drawn facing. That is done once for each.
    pub fn study(&self, definition: &Definition) {
        if is_unknown(definition) {
            let usual = self.usual.of(&definition.name);
            let usual = usual.map(Direction::from_rotation);
            let facings = Facings::new(self.look_up(&definition.name), usual);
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

    fn read(&self, file: &Path) -> Result<Option<Value>, BundleError> {
        if std::fs::metadata(file)?.len() > self.longest {
            return Err(BundleError::TooLong);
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
mod tests {
    use super::file_name;

    #[test]
    fn a_name_that_leads_somewhere_else_is_not_looked_for() {
        assert_eq!(file_name(" chair_plasto*3"), Some("chair_plasto"));
        for name in ["", "*2", "../chair", "a/b", "a\\b", "a..b", "è"] {
            assert_eq!(file_name(name), None, "{name}");
        }
    }
}
