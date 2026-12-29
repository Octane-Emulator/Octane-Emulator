//! What people look like and say of themselves, and the looks they keep in their wardrobe.

pub mod figures;
pub mod packet;
pub mod pattern;
pub mod records;
mod table;

use std::path::PathBuf;
use std::sync::Arc;

use polaris_game::room::profile::Gender;

use crate::house::Settings;
use pattern::Pattern;

/// The longest figure there is room for.
const LONGEST: usize = 256;
/// Of how many parts one is made at most.
const MOST_PARTS: usize = 24;
/// How many looks somebody can keep.
const PLACES: i32 = 10;

/// When what somebody wears is made over, so that it is for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fitting {
    /// As they come in.
    Arrival,
    /// As they dress, or put something into their wardrobe.
    Change,
    /// As they copy somebody.
    Copy,
    /// As they put on what a mannequin wears.
    Mannequin,
    /// As they go through the gate of a changing room.
    Kit,
    /// As their time in the club is over.
    ClubOver,
}

impl Fitting {
    fn all(settings: &Settings) -> Vec<Self> {
        let when = [
            (
                Self::Arrival,
                settings.flag("hotel.users.clothingvalidation.onlogin", false),
            ),
            (
                Self::Change,
                settings.flag("hotel.users.clothingvalidation.onchangelooks", false),
            ),
            (
                Self::Copy,
                settings.flag("hotel.users.clothingvalidation.onmimic", false),
            ),
            (
                Self::Mannequin,
                settings.flag("hotel.users.clothingvalidation.onmannequin", false),
            ),
            (
                Self::Kit,
                settings.flag("hotel.users.clothingvalidation.onfballgate", false),
            ),
            (
                Self::ClubOver,
                settings.flag("hotel.users.clothingvalidation.onhcexpired", false),
            ),
        ];
        when.into_iter()
            .filter_map(|(when, is_on)| is_on.then_some(when))
            .collect()
    }
}

/// Who makes clothes over: by what, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tailor {
    /// By what.
    pub pattern: Arc<Pattern>,
    /// When.
    pub when: Vec<Fitting>,
}

impl Tailor {
    /// Reads what to go by, if the hotel wants any clothes made over. Without that no clothes are.
    fn read(settings: &Settings) -> Option<Self> {
        let place = settings.text("gamedata.figuredata.url", "");
        let when = Fitting::all(settings);
        if place.is_empty() || when.is_empty() {
            return None;
        }
        match Pattern::open(&place) {
            Ok(pattern) => Some(Self {
                pattern: Arc::new(pattern),
                when,
            }),
            Err(error) => {
                tracing::error!(place, %error, "nobody's clothes are looked at, as gamedata.figuredata.url cannot be read");
                None
            }
        }
    }
}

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
    /// Who makes over what people wear, if anybody does.
    pub tailor: Option<Tailor>,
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
            tailor: None,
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
            tailor: Tailor::read(settings),
        }
    }

    /// Whether clothes are made over then.
    #[must_use]
    pub fn fits(&self, when: Fitting) -> bool {
        self.tailor
            .as_ref()
            .is_some_and(|tailor| tailor.when.contains(&when))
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
