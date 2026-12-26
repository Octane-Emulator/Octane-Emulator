//! What somebody's rank lets them do.

use std::collections::BTreeMap;

/// How far a rank holds a permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grant {
    /// Not at all.
    Denied,
    /// Everywhere.
    Held,
    /// In rooms of their own.
    InOwnRooms,
}

/// A rank, and every permission there is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Rank {
    /// Which rank.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// How high it is, which is what the client goes by.
    pub level: i32,
    /// The code of its badge.
    pub badge: String,
    /// What goes in front of the name of somebody who has it.
    pub prefix: String,
    /// The colour of that.
    pub prefix_colour: String,
    /// Every permission the hotel has, by its key, with what this rank has of it.
    pub permissions: BTreeMap<String, Grant>,
}

impl Rank {
    /// Whether the rank holds a permission everywhere.
    #[must_use]
    pub fn holds(&self, permission: &str) -> bool {
        self.permissions.get(permission) == Some(&Grant::Held)
    }

    /// As [`holds`](Self::holds), with an answer for a permission the hotel does not have.
    #[must_use]
    pub fn holds_or(&self, permission: &str, unknown: bool) -> bool {
        self.permissions
            .get(permission)
            .map_or(unknown, |grant| *grant == Grant::Held)
    }
}

#[cfg(test)]
mod tests {
    use super::{Grant, Rank};

    #[test]
    fn a_permission_for_ones_own_rooms_is_not_held_everywhere() {
        let rank = Rank {
            permissions: [
                ("held".to_owned(), Grant::Held),
                ("denied".to_owned(), Grant::Denied),
                ("own".to_owned(), Grant::InOwnRooms),
            ]
            .into(),
            ..Rank::default()
        };

        assert!(rank.holds("held"));
        assert!(!rank.holds("own"));
        assert!(!rank.holds("denied"));
        assert!(!rank.holds("unheard of"));
        assert!(rank.holds_or("unheard of", true));
        assert!(!rank.holds_or("denied", true), "denied is an answer");
    }
}
