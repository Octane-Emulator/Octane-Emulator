//! How somebody has their navigator.

use std::collections::BTreeMap;

use super::ListMode;
use super::search::trim;

/// How many searches somebody may keep.
pub const MOST_SEARCHES: usize = 50;

/// How long the parts of a search that is kept may be.
const SEARCH_LENGTH: usize = 255;

/// How many categories are remembered, and how long the name of one may be. Both come from the client.
const MOST_CATEGORIES: usize = 50;
const CATEGORY_LENGTH: usize = 64;

/// Where the window is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// Across.
    pub x: i32,
    /// Down.
    pub y: i32,
    /// How wide it is.
    pub width: i32,
    /// How high it is.
    pub height: i32,
    /// Whether the searches they keep are shown beside it.
    pub shows_searches: bool,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            x: 100,
            y: 100,
            width: 425,
            height: 535,
            shows_searches: false,
        }
    }
}

/// How somebody has a block of rooms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shown {
    /// How it is drawn.
    pub mode: ListMode,
    /// Whether it is folded up.
    pub is_closed: bool,
}

/// A search somebody keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// Its number in the database.
    pub id: i32,
    /// The tab.
    pub view: String,
    /// What was typed.
    pub text: String,
}

/// How somebody has their navigator.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Personal {
    /// Where the window is.
    pub window: Window,
    /// How they have each block, by its name.
    pub blocks: BTreeMap<String, Shown>,
    /// The searches they keep, oldest first.
    pub searches: Vec<Saved>,
    /// Whether they have never had the ones the hotel gives everybody.
    pub lacks_first: bool,
}

impl Personal {
    /// How a block is drawn that is like this unless they have chosen.
    pub(super) fn mode(&self, block: &str, otherwise: ListMode) -> ListMode {
        self.blocks.get(block).map_or(otherwise, |shown| shown.mode)
    }

    /// Whether they have folded a block up.
    pub(super) fn is_closed(&self, block: &str) -> bool {
        self.blocks.get(block).is_some_and(|shown| shown.is_closed)
    }

    /// Changes how they have a block. Says how it is now, or `None` if it is not to be remembered.
    pub fn set(&mut self, block: &str, change: impl FnOnce(&mut Shown)) -> Option<Shown> {
        if !self.blocks.contains_key(block) {
            let is_blank = block.chars().all(char::is_whitespace);
            let is_too_long = block.encode_utf16().count() > CATEGORY_LENGTH;
            if is_blank || is_too_long || self.blocks.len() >= MOST_CATEGORIES {
                return None;
            }
        }
        let shown = self.blocks.entry(block.to_owned()).or_default();
        change(shown);
        Some(*shown)
    }
}

/// A part of a search as it is kept.
#[must_use]
pub fn trimmed(text: &str) -> &str {
    cut(trim(text), SEARCH_LENGTH)
}

/// The beginning of a text, as long as the reference implementation measures it. A letter that would be
/// cut in two is left out.
pub(crate) fn cut(text: &str, length: usize) -> &str {
    let mut left = length;
    let end = text.char_indices().find_map(|(at, char)| {
        let Some(rest) = left.checked_sub(char.len_utf16()) else {
            return Some(at);
        };
        left = rest;
        None
    });
    end.and_then(|end| text.get(..end)).unwrap_or(text)
}

#[cfg(test)]
mod tests {
    use super::{ListMode, Personal, cut};

    #[test]
    fn a_text_is_cut_before_what_does_not_fit() {
        assert_eq!(cut("abc", 3), "abc");
        assert_eq!(cut("abcd", 3), "abc");
        assert_eq!(cut("ab😀", 3), "ab");
    }

    #[test]
    fn a_client_cannot_have_any_number_of_blocks_remembered() {
        let mut personal = Personal::default();
        let mut close = |block: &str| personal.set(block, |shown| shown.is_closed = true);
        assert!(close(" ").is_none());
        assert!(close(&"x".repeat(65)).is_none());
        for number in 0..50 {
            assert!(close(&number.to_string()).is_some());
        }
        assert!(close("one more").is_none());

        let again = personal.set("7", |shown| shown.mode = ListMode::Thumbnails);
        assert!(again.is_some_and(|shown| shown.is_closed));
    }
}
