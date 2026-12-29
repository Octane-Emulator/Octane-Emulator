//! Badges that people draw themselves.
//!
//! Somebody draws one in the client, which sends it to a page. It becomes a file beside the badges of the hotel, a row in
//! `user_custom_badge` and a badge of theirs. [`page`] is what is asked, [`drawing`] what a picture has to be and what is
//! made of it, and [`records`] what is kept.

pub mod drawing;
pub mod page;
pub mod records;
mod table;

use crate::cinema::cut;
use crate::navigator::trim;

/// How many somebody may have.
pub const MOST: usize = 5;
/// The longest name one can have.
const LONGEST_NAME: usize = 64;
/// The longest description.
const LONGEST_TEXT: usize = 255;
/// How many signs of its name are made up.
const MADE_UP: usize = 5;

/// One that somebody has drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Emblem {
    /// Its number.
    pub id: i32,
    /// Whose it is.
    pub user: i32,
    /// The code of the badge, which is another one each time it is drawn anew.
    pub code: String,
    /// What it is called.
    pub name: String,
    /// What is said of it.
    pub text: String,
    /// When it was first drawn, in seconds since 1970.
    pub made: i32,
    /// When it was last.
    pub changed: i32,
}

/// Where they go, and what they cost.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terms {
    /// The folder they are put in.
    pub folder: String,
    /// Where clients find that.
    pub address: String,
    /// What one costs, if it does.
    pub price: i32,
    /// In which currency, -1 being credits.
    pub currency: i32,
}

impl Default for Terms {
    fn default() -> Self {
        Self {
            folder: "/var/www/gamedata/c_images/album1584".to_owned(),
            address: "/gamedata/c_images/album1584".to_owned(),
            price: 0,
            currency: -1,
        }
    }
}

impl Terms {
    /// Where clients find one.
    #[must_use]
    pub fn address_of(&self, code: &str) -> String {
        match self.address.as_str() {
            "" => String::new(),
            base if base.ends_with('/') => format!("{base}{code}.gif"),
            base => format!("{base}/{code}.gif"),
        }
    }
}

/// Whether a badge of this code is one that somebody has drawn. No other name ever comes near a file.
#[must_use]
pub fn is_drawn(code: &str) -> bool {
    let Some((made_up, at)) = code
        .strip_prefix("CUST")
        .and_then(|rest| rest.split_once('-'))
    else {
        return false;
    };
    made_up.len() == MADE_UP
        && made_up
            .bytes()
            .all(|sign| sign.is_ascii_uppercase() || sign.is_ascii_digit())
        && !at.is_empty()
        && at.bytes().all(|sign| sign.is_ascii_digit())
}

/// A code for one, of these random bytes and the time.
#[must_use]
pub fn code(random: [u8; MADE_UP], at: i64) -> String {
    const SIGNS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let signs = random.map(|byte| {
        let sign = SIGNS.get(usize::from(byte) % SIGNS.len());
        char::from(sign.copied().unwrap_or(b'A'))
    });
    format!("CUST{}-{at}", String::from_iter(signs))
}

fn tidy(text: &str, longest: usize) -> String {
    let is_said = |sign: &char| *sign >= ' ' && *sign != '\u{7f}';
    let said: String = text.chars().filter(is_said).collect();
    trim(&cut(&said, longest)).to_owned()
}

/// What one is called, of what somebody has written.
#[must_use]
pub fn name(text: &str) -> String {
    tidy(text, LONGEST_NAME)
}

/// What is said of one.
#[must_use]
pub fn description(text: &str) -> String {
    tidy(text, LONGEST_TEXT)
}
