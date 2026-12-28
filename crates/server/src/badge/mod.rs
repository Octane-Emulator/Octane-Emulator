//! The badges people have, and which of them they wear.

pub mod packet;
pub mod records;
pub(crate) mod table;
mod tally;

use std::collections::HashMap;

use polaris_game::Pinned;

pub(crate) use self::tally::Tally;
use crate::shop::NewBadge;

/// How many badges somebody can wear.
pub const WORN: i32 = 5;

/// How long the code of a badge can be.
const CODE_LENGTH: usize = 32;

/// A badge somebody has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    /// The number it has as theirs.
    pub id: i32,
    /// Which badge.
    pub code: String,
    /// Where they wear it, from 1 to [`WORN`], or 0 if they do not.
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

/// How many people have each badge, by its code.
pub type Owners = HashMap<String, i32>;

/// Whether there can be a badge with this code.
#[must_use]
pub fn is_code(code: &str) -> bool {
    !code.is_empty() && code.chars().count() <= CODE_LENGTH
}

/// Which badges are worn when somebody asks to wear these, each after the place it is to go to. No place has two of them,
/// and no badge is worn twice.
#[must_use]
pub fn put_on(badges: &[Badge], wanted: &[(i32, String)]) -> Vec<Badge> {
    let mut worn: Vec<Badge> = Vec::new();
    for (slot, code) in wanted {
        let badge = badges.iter().find(|badge| is_same(&badge.code, code));
        if let Some(badge) = badge
            && !worn
                .iter()
                .any(|other| other.id == badge.id || other.slot == *slot)
        {
            worn.push(Badge {
                slot: *slot,
                ..Badge::clone(badge)
            });
        }
    }
    worn
}

/// Whether two codes are of the same badge.
#[must_use]
pub fn is_same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{Badge, is_code, put_on};

    #[test]
    fn a_badge_is_worn_once_and_no_place_has_two() {
        let badge = |id, code: &str| Badge {
            id,
            code: code.to_owned(),
            slot: 0,
        };
        let badges = [badge(1, "ADM"), badge(2, "ACH_1"), badge(3, "VIP")];
        let wanted = [
            (1, "ach_1"),
            (2, "ADM"),
            (3, "ADM"),
            (2, "VIP"),
            (4, "GONE"),
        ];
        let wanted = wanted.map(|(slot, code)| (slot, code.to_owned()));
        let worn = put_on(&badges, &wanted);
        let worn: Vec<_> = worn.iter().map(|badge| (badge.id, badge.slot)).collect();
        assert_eq!(worn, [(2, 1), (1, 2)]);
    }

    #[test]
    fn a_code_has_to_fit_where_it_is_kept() {
        assert!(is_code(&"x".repeat(32)));
        assert!(!is_code(&"x".repeat(33)));
        assert!(!is_code(""));
    }
}
