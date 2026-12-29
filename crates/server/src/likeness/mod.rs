//! Pictures that people put on their profiles themselves: one for the banner and one for the background.
//!
//! The client cuts a picture to size and sends it to a page. It is read here and written anew, so that nothing but its
//! points comes into the folder. [`page`] is what is asked, [`album`] what becomes of the files, and [`records`] what the
//! database knows of them.

pub mod album;
pub mod page;
pub mod records;
mod table;

use std::path::PathBuf;
use std::time::Duration;

use crate::house::Settings;
use crate::navigator::trim;
use crate::soundboard::folder::is_blank;

/// The most bytes there may be of one.
pub const LARGEST: usize = 460_800;
/// How many of each kind somebody can keep, to show again.
pub const MOST: usize = 6;

/// Where a picture goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// On top.
    Banner,
    /// Behind it all.
    Background,
}

impl Kind {
    /// Both, in the order the database has them.
    pub const ALL: [Self; 2] = [Self::Banner, Self::Background];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Banner => "banner",
            Self::Background => "background",
        }
    }

    /// The one of this name, in large letters or small.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let mut kinds = Self::ALL.into_iter();
        kinds.find(|kind| kind.name().eq_ignore_ascii_case(name))
    }

    /// How wide and how high one is.
    #[must_use]
    pub const fn size(self) -> (u32, u32) {
        match self {
            Self::Banner => (1280, 220),
            Self::Background => (1280, 1380),
        }
    }
}

/// Where the pictures are, and how often somebody can put up another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumCare {
    /// The folder.
    pub folder: PathBuf,
    /// How long it takes until somebody can again.
    pub pause: Duration,
}

impl Default for AlbumCare {
    fn default() -> Self {
        Self::read(&Settings::default())
    }
}

impl AlbumCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        const USUAL: &str = "profile-images";
        let folder = settings.text("profile.images.location", USUAL);
        let folder = if is_blank(&folder) {
            USUAL.to_owned()
        } else {
            folder
        };
        let pause: i32 = settings.number("profile.images.cooldown_seconds", 60);
        Self {
            folder: folder.into(),
            pause: Duration::from_secs(pause.try_into().unwrap_or(0)),
        }
    }
}

/// Whether a file of this name is one of these pictures. No other name ever comes near a file.
#[must_use]
pub fn is_picture(name: &str) -> bool {
    let Some((name, "jpg" | "gif")) = name.split_once('.') else {
        return false;
    };
    let mut parts = name.split('_');
    let (user, kind, made_up) = (parts.next(), parts.next(), parts.next());
    let (Some(user), Some("banner" | "background"), Some(made_up), None) =
        (user, kind, made_up, parts.next())
    else {
        return false;
    };
    let is_made_up = |sign: u8| matches!(sign, b'0'..=b'9' | b'a'..=b'f');
    !user.is_empty()
        && user.bytes().all(|sign| sign.is_ascii_digit())
        && made_up.len() == 16
        && made_up.bytes().all(is_made_up)
}

/// A background somebody has mixed of two colours, at an angle, with a card of the hotel over it. Nothing is none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mixture {
    /// All of it, as the client writes it.
    pub written: String,
    /// The number of the card, or 0.
    pub card: i32,
}

impl Mixture {
    /// Reads one, if it is one.
    #[must_use]
    pub fn read(written: &str) -> Option<Self> {
        let written = trim(written).to_lowercase();
        if written.is_empty() {
            return Some(Self::default());
        }
        let mut parts = written.split(';');
        let mut next = || parts.next().unwrap_or_default();
        let is_colour = |colour: &str| {
            let is_digit = |sign: u8| matches!(sign, b'0'..=b'9' | b'a'..=b'f');
            colour.len() == 6 && colour.bytes().all(is_digit)
        };
        let is_right = is_colour(next())
            && is_colour(next())
            && matches!(
                next(),
                "0" | "45" | "90" | "135" | "180" | "225" | "270" | "315"
            );
        let card = next();
        let is_card =
            (1..=4).contains(&card.len()) && card.bytes().all(|sign| sign.is_ascii_digit());
        let card = card.parse().ok()?;
        (is_right && is_card && parts.next().is_none()).then_some(Self { written, card })
    }
}
