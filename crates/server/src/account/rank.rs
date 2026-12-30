//! What somebody's rank lets them do.

use std::collections::BTreeMap;

use crate::permission::Own;

/// How far a rank holds a permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grant {
    /// Not at all.
    Denied,
    /// Everywhere.
    Held,
    /// In rooms they hold rights in.
    InOwnRooms,
}

impl Grant {
    /// What the emulator calls it where it writes down what has changed.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Denied => "DISALLOWED",
            Self::Held => "ALLOWED",
            Self::InOwnRooms => "ROOM_OWNER",
        }
    }
}

/// How much money somebody gets every so often, for being in the hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Allowance {
    /// Credits.
    pub credits: i32,
    /// Duckets.
    pub duckets: i32,
    /// Points.
    pub points: i32,
    /// Points for the game of the week.
    pub week: i32,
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
    /// Whether what somebody of it types with a colon in front is written down.
    pub logs_commands: bool,
    /// The effect that comes with it, or 0.
    pub effect: i32,
    /// How many rooms somebody of it may have, if that is more than the hotel gives everybody.
    pub most_rooms: i32,
    /// How many favourite rooms somebody of it may have, if that is more than the hotel gives everybody.
    pub most_favourites: i32,
    /// How many friends somebody of it may have, if that is more than they may anyway.
    pub most_friends: i32,
    /// How many seconds somebody of it waits between two pads of the soundboard, or fewer than none for the usual.
    pub sound_pause: i32,
    /// What somebody of it gets for being in the hotel.
    pub allowance: Allowance,
    /// Every permission the hotel has, by its key, with what this rank has of it.
    pub permissions: BTreeMap<String, Grant>,
}

impl Rank {
    /// The same rank with what somebody has of their own over it.
    #[must_use]
    pub fn with(&self, own: &[Own]) -> Self {
        let mut rank = self.clone();
        let own = own.iter().map(|own| (own.key.clone(), own.grant));
        rank.permissions.extend(own);
        rank
    }

    /// Whether the rank holds a permission everywhere.
    #[must_use]
    pub fn holds(&self, permission: &str) -> bool {
        self.permissions.get(permission) == Some(&Grant::Held)
    }

    /// Whether the rank holds a permission in a room, given whether whoever has it holds rights there.
    #[must_use]
    pub fn holds_in_room(&self, permission: &str, with_rights: bool) -> bool {
        match self.permissions.get(permission) {
            Some(Grant::Held) => true,
            Some(Grant::InOwnRooms) => with_rights,
            Some(Grant::Denied) | None => false,
        }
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
        assert!(rank.holds_in_room("own", true));
        assert!(!rank.holds_in_room("own", false));
        assert!(rank.holds_in_room("held", false));
        assert!(!rank.holds_in_room("denied", true));
        assert!(rank.holds_or("unheard of", true));
        assert!(!rank.holds_or("denied", true), "denied is an answer");
    }
}
