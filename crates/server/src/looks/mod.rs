//! What people look like and say of themselves, and the looks they keep in their wardrobe.

pub mod figures;
pub mod packet;
pub mod records;
mod table;

use std::path::PathBuf;

use polaris_game::room::profile::Gender;

use crate::house::Settings;

/// The longest figure there is room for.
const LONGEST: usize = 256;
/// Of how many parts one is made at most.
const MOST_PARTS: usize = 24;
/// How many looks somebody can keep.
const PLACES: i32 = 10;

/// What is settled about looks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooksCare {
    /// How long a motto may be.
    pub longest_motto: usize,
    /// Whether clothing that is sold is only for those who have it.
    pub checks_sold: bool,
    /// Whether what is for the club, and keeping looks, is only for those who are in it.
    pub checks_club: bool,
    /// Where the client's `FigureData.json` is, if that is said.
    pub figures: String,
    /// Where the client's data is.
    pub assets: String,
    /// Where the client's data of furniture is, beside which that of figures may be.
    pub furniture: String,
}

impl Default for LooksCare {
    fn default() -> Self {
        Self {
            longest_motto: 38,
            checks_sold: true,
            checks_club: false,
            figures: String::new(),
            assets: String::new(),
            furniture: String::new(),
        }
    }
}

impl LooksCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let otherwise = Self::default();
        Self {
            longest_motto: settings.number("motto.max_length", otherwise.longest_motto),
            checks_sold: settings.flag("hotel.users.clothingvalidation.soldsets", true),
            checks_club: settings.flag("hotel.users.clothingvalidation.clubsets", false),
            figures: settings.text("items.figuredata.path", ""),
            assets: settings.text("furni.editor.asset.base.path", ""),
            furniture: settings.text("items.furnidata.path", ""),
        }
    }

    /// Where the client's data of figures is, if it can be found.
    #[must_use]
    pub fn find_figures(&self) -> Option<PathBuf> {
        let said = self.figures.trim();
        if !said.is_empty() {
            return Some(PathBuf::from(said)).filter(|file| file.is_file());
        }
        let assets = PathBuf::from(&self.assets);
        let furniture = [assets.join("furnidata"), assets.join("FurnitureData.json")]
            .into_iter()
            .filter(|_| !self.assets.is_empty())
            .chain((!self.furniture.is_empty()).then(|| PathBuf::from(&self.furniture)))
            .find(|place| place.exists())?;
        let beside = furniture.parent().map(PathBuf::from);
        let folders = [furniture.is_dir().then_some(furniture), beside];
        let names = [
            "FigureData.json",
            "FigureData.jsonc",
            "figuredata.json",
            "figuredata.jsonc",
        ];
        let files = folders
            .into_iter()
            .flatten()
            .flat_map(|folder| names.map(|name| folder.join(name)));
        files.into_iter().find(|file| file.is_file())
    }
}

/// A look somebody keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// At which place in the wardrobe.
    pub slot: i32,
    /// What it is.
    pub figure: String,
    /// As which of the two it is drawn.
    pub gender: Gender,
}

/// Whether a figure is put together as one is, whatever it is made of.
#[must_use]
pub fn is_figure(figure: &str) -> bool {
    let figure = figure.trim_matches(|sign| sign <= ' ');
    let is_part = |part: &str| {
        let mut pieces = part.split('-');
        let sort = pieces.next().unwrap_or_default();
        let is_sort = sort.len() == 2 && sort.bytes().all(|byte| byte.is_ascii_alphabetic());
        let numbers: Vec<&str> = pieces.collect();
        let is_number = |number: &&str| {
            (1..=9).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit())
        };
        is_sort && (1..=5).contains(&numbers.len()) && numbers.iter().all(is_number)
    };
    figure.len() <= LONGEST
        && figure.split('.').count() <= MOST_PARTS
        && figure.split('.').all(is_part)
}

/// Whether somebody can keep this figure at this place.
#[must_use]
pub fn is_kept(slot: i32, figure: &str) -> bool {
    (1..=PLACES).contains(&slot) && figure.len() <= LONGEST && is_figure(figure)
}

/// The sets of a figure that are sold and that somebody does not have, in the order they are worn.
#[must_use]
pub fn not_theirs(figure: &str, is_sold: impl Fn(i32) -> bool, theirs: &[i32]) -> Vec<i32> {
    let mut sets = Vec::new();
    for part in figure.split('.') {
        let set = part.split('-').nth(1).and_then(|set| set.parse().ok());
        if let Some(set) = set
            && is_sold(set)
            && !theirs.contains(&set)
            && !sets.contains(&set)
        {
            sets.push(set);
        }
    }
    sets
}
