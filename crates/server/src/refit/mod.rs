//! Changing furniture from within the hotel: what the database says of it, and what the client's own files do. See
//! [`gamedata`](crate::gamedata) for those.

mod import;
pub mod packet;
pub mod records;
mod table;
mod wish;
mod work;

use std::sync::LazyLock;

pub use import::{Import, Imports, is_address};
pub use wish::{Change, Column, Draft, Odd, Value, changes};
pub use work::{Done, Task, edit, revert, take_apart};

/// How many pieces are on a page of what was found.
pub const PAGE: i32 = 20;

/// The longest text that is looked for, in UTF-16 units.
const LONGEST_QUERY: usize = 100;

/// Everything furniture can behave like in the emulator, sorted.
static BEHAVIOURS: LazyLock<Vec<&str>> =
    LazyLock::new(|| include_str!("behaviours.txt").lines().collect());

/// Everything furniture can behave like.
#[must_use]
pub fn behaviours() -> &'static [&'static str] {
    &BEHAVIOURS
}

/// What somebody looks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Search {
    /// A part of its name, or its number.
    pub text: String,
    /// Which sort, by its letter. All if there is none.
    pub sort: String,
    /// What it is ordered by.
    pub by: String,
    /// Which way round.
    pub direction: String,
    /// How many are passed over.
    pub skipped: i32,
    /// Names of furniture that people call what is looked for.
    pub called: Vec<String>,
}

impl Search {
    /// A search for the pieces on a page. A page further than can be counted is an empty one.
    #[must_use]
    pub fn new(text: &str, sort: String, page: i32, (by, direction): (String, String)) -> Self {
        let skipped = page.wrapping_sub(1).wrapping_mul(PAGE);
        Self {
            text: crate::cinema::cut(text, LONGEST_QUERY),
            sort,
            by,
            direction,
            skipped: if skipped < 0 { i32::MAX } else { skipped },
            called: Vec::new(),
        }
    }
}

/// What the database says of a piece.
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "each is a switch of its own")]
pub struct Piece {
    /// Its number.
    pub id: i32,
    /// Its number for the client.
    pub sprite: i32,
    /// What it is called.
    pub name: String,
    /// What people call it.
    pub title: String,
    /// What sort it is, as a letter.
    pub sort: String,
    /// How wide it is.
    pub width: i32,
    /// How long it is.
    pub length: i32,
    /// How high it is.
    pub height: f64,
    /// Whether something may be put on it.
    pub is_stacked_on: bool,
    /// Whether people may walk on it.
    pub is_walked_on: bool,
    /// Whether they may sit on it.
    pub is_sat_on: bool,
    /// Whether they may lie on it.
    pub is_lain_on: bool,
    /// What it behaves like.
    pub behaviour: String,
    /// How many states it has.
    pub states: i32,
}

/// What else the database says of a piece.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[expect(clippy::struct_excessive_bools, reason = "each is a switch of its own")]
pub struct Extras {
    /// Whether it may be given away.
    pub is_giftable: bool,
    /// Whether it may be traded.
    pub is_tradable: bool,
    /// Whether it may go into the recycler.
    pub is_recyclable: bool,
    /// Whether it may be put up for sale.
    pub is_sellable: bool,
    /// Whether copies are one pile.
    pub is_stackable: bool,
    /// What comes out of it.
    pub gives: String,
    /// What it is set to.
    pub details: String,
    /// The effect that it is on a man.
    pub effect: i32,
    /// The effect that it is on a woman.
    pub effect_on_women: i32,
    /// What people wear who walk on it.
    pub costume: String,
    /// How high it is in each state.
    pub heights: String,
    /// What is said of it, if the table has that.
    pub description: String,
}

/// An offer in the shop that a piece is in.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mention {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// What it costs.
    pub credits: i32,
    /// What it costs besides.
    pub points: i32,
    /// Of what.
    pub currency: i32,
    /// The page it is on.
    pub page: i32,
    /// What that is called.
    pub caption: String,
}

/// Everything about a piece.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Dossier {
    /// What the database says.
    pub piece: Piece,
    /// What else it says.
    pub extras: Extras,
    /// How many copies there are.
    pub copies: i32,
    /// The offers it is in.
    pub offers: Vec<Mention>,
}

/// What came of being rid of a piece.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Removal {
    /// It is gone.
    Gone,
    /// There was none.
    NotFound,
    /// People have so many copies.
    InUse(i32),
    /// So many offers have it.
    Offered(i32),
}

/// What somebody did with the files, as it is written down.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Note {
    /// Who.
    pub user: i32,
    /// With which piece.
    pub classname: String,
    /// What: `edit`, `create` or `revert`.
    pub action: &'static str,
    /// What it was called.
    pub before: String,
    /// What it is called.
    pub after: String,
    /// What is said of it.
    pub description: String,
    /// When, in seconds since 1970.
    pub at: i64,
}
