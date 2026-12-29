//! The builders' club: what people have on loan from it, how much of that they may have, and what becomes of rooms for it.
//!
//! What somebody has on loan is in a room and nowhere else. A room with any of it in is hidden for as long as its owner is
//! not in the club.

pub mod packet;
pub mod records;
pub(crate) mod table;

use crate::room::Access;

/// How much somebody may have who is not in the club.
const ON_TRIAL: i32 = 50;
/// How much anybody in the club may have at least.
const IN_THE_CLUB: i32 = 500;
/// For how many days somebody has to join at once to have more, and how much that is.
const LONGER: [(i32, i32); 2] = [(93, 1500), (31, 1000)];

/// How much somebody may have on loan more than others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Allotment {
    /// How much, while they are in the club, for the longest they ever joined for at once.
    pub longest: i32,
    /// How much they have bought on top of that.
    pub bonus: i32,
}

impl Allotment {
    /// How much somebody may have on loan.
    #[must_use]
    pub fn most(self, is_member: bool) -> i32 {
        let most = if is_member {
            IN_THE_CLUB.max(self.longest)
        } else {
            ON_TRIAL
        };
        most.saturating_add(self.bonus.max(0))
    }

    /// What there is to it when somebody joins for so many days at once.
    #[must_use]
    pub fn for_days(days: i32) -> Self {
        let longest = LONGER.into_iter().find(|&(least, _)| days >= least);
        Self {
            longest: longest.map_or(0, |(_, most)| most),
            bonus: 0,
        }
    }

    /// The two together: whichever they joined longest for, and all that they have bought.
    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            longest: self.longest.max(other.longest),
            bonus: self.bonus.saturating_add(other.bonus),
        }
    }
}

/// How somebody stands with the club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Builder {
    /// How much they have on loan.
    pub placed: i32,
    /// Whether they are in it.
    pub is_member: bool,
    /// How much they may have more than others.
    pub allotment: Allotment,
}

impl Builder {
    /// Whether they may have no more.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.placed >= self.allotment.most(self.is_member)
    }
}

/// Something somebody is to have on loan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loan {
    /// On whose account.
    pub borrower: i32,
    /// The room it is for.
    pub room: i32,
    /// Which piece in the catalogue it is.
    pub article: i32,
    /// The state it begins in.
    pub state: String,
}

/// How open a room is, and how open it is when nothing keeps it hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Front {
    /// Who may come in.
    pub access: Access,
    /// Who might before it was hidden.
    pub before: Access,
    /// Whether it is hidden for what is in it.
    pub is_hidden: bool,
}

/// What became of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// Nothing that anybody hears of.
    None,
    /// It is hidden from now on.
    Hidden,
    /// It is not any more.
    Shown,
}

impl Front {
    /// How open a room is now that there is this in it, and its owner is in the club or not.
    #[must_use]
    pub fn turned(self, has_loans: bool, is_member: bool) -> (Self, Turn) {
        let hidden = Self {
            access: Access::Invisible,
            is_hidden: true,
            ..self
        };
        match (has_loans && !is_member, self.is_hidden) {
            (true, true) => (hidden, Turn::None),
            (true, false) => {
                let before = self.access;
                (Self { before, ..hidden }, Turn::Hidden)
            }
            (false, true) => {
                let shown = Self {
                    access: self.before,
                    is_hidden: false,
                    ..self
                };
                (shown, Turn::Shown)
            }
            (false, false) => (self, Turn::None),
        }
    }
}

/// A room of which it was looked whether it is to be hidden.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Looked {
    /// Which.
    pub room: i32,
    /// Whose it is.
    pub owner: i32,
    /// How open it is now.
    pub front: Front,
    /// What became of it.
    pub turn: Turn,
}

#[cfg(test)]
mod tests {
    use super::{Allotment, Front, Turn};
    use crate::room::Access;

    #[test]
    fn whoever_joins_for_longer_may_have_more() {
        let days = [0, 30, 31, 92, 93, 400].map(|days| Allotment::for_days(days).most(true));
        assert_eq!(days, [500, 500, 1000, 1000, 1500, 1500]);
        let long = Allotment::for_days(93).and(Allotment {
            longest: 0,
            bonus: 40,
        });
        assert_eq!((long.most(true), long.most(false)), (1540, 90));
        let least = Allotment {
            longest: 0,
            bonus: -5,
        };
        assert_eq!(least.most(false), 50);
    }

    #[test]
    fn a_room_is_as_open_as_it_was_once_it_is_no_longer_hidden() {
        let open = Front {
            access: Access::Password,
            before: Access::Open,
            is_hidden: false,
        };
        assert_eq!(open.turned(true, true), (open, Turn::None));
        assert_eq!(open.turned(false, false), (open, Turn::None));
        let (hidden, turn) = open.turned(true, false);
        assert_eq!(turn, Turn::Hidden);
        assert_eq!((hidden.access, hidden.is_hidden), (Access::Invisible, true));
        // Whoever opens it in its window finds it hidden again.
        let opened = Front {
            access: Access::Open,
            ..hidden
        };
        assert_eq!(opened.turned(true, false), (hidden, Turn::None));
        let (shown, turn) = hidden.turned(true, true);
        assert_eq!((shown.access, turn), (Access::Password, Turn::Shown));
    }
}
