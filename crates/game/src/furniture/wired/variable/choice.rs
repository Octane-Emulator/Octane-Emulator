//! What boxes go by that choose among people or furniture by a variable.

use super::{Holder, Operand, Order, Variable};

/// What a selector goes by that finds whoever has a variable, or whatever does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Having {
    /// Whether it is people it finds, or furniture.
    pub of: Holder,
    /// The variable, if one was chosen.
    pub variable: Option<Variable>,
    /// Whether the number of it matters, and not only that it is there.
    pub by_number: bool,
    /// How that has to compare.
    pub order: Order,
    /// With what.
    pub with: Operand,
}

impl Having {
    /// What one goes by that nobody has set.
    pub(in crate::furniture::wired) fn fresh(of: Holder) -> Self {
        Self {
            of,
            variable: None,
            by_number: false,
            order: Order::Same,
            with: Operand::default(),
        }
    }
}

/// What an extra goes by that leaves only the first of what selectors have found, in the order of a variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranking {
    /// Whether it is about the people, or about the furniture.
    pub of: Holder,
    /// The variable, if one was chosen.
    pub variable: Option<Variable>,
    /// What comes first.
    pub rank: Rank,
    /// How many it leaves.
    pub amount: Operand,
}

impl Ranking {
    /// The most it can leave.
    const MOST: i32 = 10_000;

    /// What one goes by that nobody has set.
    #[must_use]
    pub fn new(of: Holder) -> Self {
        Self {
            of,
            variable: None,
            rank: Rank::Highest,
            amount: Operand {
                number: 1,
                ..Operand::default()
            },
        }
    }

    /// As near to this many as it can leave.
    #[must_use]
    pub fn amount(number: i32) -> i32 {
        number.clamp(0, Self::MOST)
    }
}

/// What comes first in the order of a variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rank {
    /// The greatest number.
    Highest,
    /// The least.
    Lowest,
    /// Whatever has had it for longest.
    Oldest,
    /// Whatever has got it last.
    Newest,
    /// That whose number has not changed for longest.
    LongestUnchanged,
    /// That whose number has changed last.
    LastChanged,
}

impl Rank {
    const ALL: [Self; 6] = [
        Self::Highest,
        Self::Lowest,
        Self::Oldest,
        Self::Newest,
        Self::LongestUnchanged,
        Self::LastChanged,
    ];

    /// The one of this number. Any other is for the greatest number.
    #[must_use]
    pub fn of(number: i32) -> Self {
        let mut all = Self::ALL.into_iter();
        let rank = all.find(|rank| rank.number() == number);
        rank.unwrap_or(Self::Highest)
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Highest => 0,
            Self::Lowest => 1,
            Self::Oldest => 2,
            Self::Newest => 3,
            Self::LongestUnchanged => 4,
            Self::LastChanged => 5,
        }
    }

    /// Whether it goes by the number, and not by when that was got or changed.
    #[must_use]
    pub const fn is_by_number(self) -> bool {
        matches!(self, Self::Highest | Self::Lowest)
    }
}
