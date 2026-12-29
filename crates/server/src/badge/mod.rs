//! The badges people have, and which of them they wear.

pub mod packet;
pub mod records;
pub(crate) mod table;

use polaris_game::Pinned;

use crate::shop::NewBadge;

/// How long the code of a badge can be.
const CODE_LENGTH: usize = 32;

/// A badge somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    /// The number it has as theirs.
    pub id: i32,
    /// Which badge.
    pub code: String,
    /// Where they wear it, from 1 to [`PLACES`](crate::insignia::PLACES), or 0 if they do not.
    pub slot: i32,
}

impl From<&NewBadge> for Badge {
    fn from(new: &NewBadge) -> Self {
        Self {
            id: new.id,
            code: new.code.clone(),
            slot: 0,
        }
    }
}

impl From<&Badge> for Pinned {
    fn from(badge: &Badge) -> Self {
        Self {
            code: badge.code.clone(),
            is_worn: badge.slot > 0,
        }
    }
}

/// Whether there can be a badge with this code.
#[must_use]
pub fn is_code(code: &str) -> bool {
    !code.is_empty() && code.chars().count() <= CODE_LENGTH
}

/// Whether two codes are of the same badge.
#[must_use]
pub fn is_same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::is_code;

    #[test]
    fn a_code_has_to_fit_where_it_is_kept() {
        assert!(is_code(&"x".repeat(32)));
        assert!(!is_code(&"x".repeat(33)));
        assert!(!is_code(""));
    }
}
