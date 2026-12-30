//! What people look like and say of themselves, and the looks they keep in their wardrobe.

pub mod figures;
pub mod packet;
pub mod pattern;
pub mod records;
mod table;

use std::path::PathBuf;
use std::sync::Arc;

use octane_game::room::profile::Gender;

use crate::gamedata::download::Downloads;
use crate::gamedata::source::{Places, is_address};
use crate::house::Settings;
use figures::Figures;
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
    /// Where the client's `FigureData.json` is, or the folder it is split into, if that is said.
    pub figures: String,
    /// The settings of the client, which say where its data is.
    pub renderer: String,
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
            renderer: String::new(),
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
            renderer: settings.text("furni.editor.renderer.config.path", ""),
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

    /// Where the client's data of figures is, if it can be found. If it is on the web it is fetched first.
    #[must_use]
    pub fn find_figures(&self, downloads: &Downloads) -> Option<PathBuf> {
        let said = self.figures.trim();
        if is_address(said) {
            return downloads.find(said).found().map(PathBuf::from);
        }
        if !said.is_empty() {
            return Some(PathBuf::from(said)).filter(|place| place.exists());
        }
        let places = Places {
            renderer: &self.renderer,
            assets: &self.assets,
            path: &self.furniture,
        };
        let beside = places.look(downloads).path.and_then(|furniture| {
            let folder = furniture.parent().map(PathBuf::from);
            let folders = [furniture.is_dir().then_some(furniture), folder];
            let files = folders.iter().flatten();
            files
                .flat_map(|folder| FILES.map(|name| folder.join(name)))
                .find(|file| file.is_file())
                .or_else(|| {
                    let mut split = folders.iter().flatten().map(|folder| folder.join(FOLDER));
                    split.find(|folder| figures::is_split(folder))
                })
        });
        beside.or_else(|| {
            let address = beside_address(&self.furniture)?;
            downloads.find(&address).found().map(PathBuf::from)
        })
    }

    /// Whether anything has to be fetched for it.
    #[must_use]
    pub fn is_on_the_web(&self) -> bool {
        is_address(&self.figures) || (self.figures.trim().is_empty() && is_address(&self.furniture))
    }
}

/// What the client's data of figures may be called.
const FILES: [&str; 4] = [
    "FigureData.json",
    "FigureData.jsonc",
    "figuredata.json",
    "figuredata.jsonc",
];

/// What the folder is called that it is split into.
const FOLDER: &str = "figuredata";

/// The address of the data of figures that is beside this one.
fn beside_address(address: &str) -> Option<String> {
    let address = address.trim();
    if !is_address(address) {
        return None;
    }
    let path = address.split(['?', '#']).next()?;
    let (scheme, rest) = path.split_once("://")?;
    let folder = rest.rsplit_once('/').map_or(rest, |(folder, _)| folder);
    let [name, ..] = FILES;
    Some(format!("{scheme}://{folder}/{name}"))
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

/// A figure somebody wants to wear, and what in it is not theirs. Whoever asks may have to read a file for that, so the
/// hotel's thread must not.
#[derive(Debug)]
pub struct Fancy {
    /// Who knows what is for everybody.
    pub figures: Arc<Figures>,
    /// The sets they do not have, each with whether some furniture holds it.
    pub sets: Vec<(i32, bool)>,
    /// The figure, if they may not wear what is for the club.
    pub without_club: Option<String>,
}

impl Fancy {
    /// Whether they may wear it.
    #[must_use]
    pub fn is_granted(&self) -> bool {
        let is_for_all =
            |&(set, is_in_furniture): &(i32, bool)| self.figures.is_for_all(set, is_in_furniture);
        let figure = self.without_club.as_ref();
        self.sets.iter().all(is_for_all) && !figure.is_some_and(|it| self.figures.needs_club(it))
    }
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
