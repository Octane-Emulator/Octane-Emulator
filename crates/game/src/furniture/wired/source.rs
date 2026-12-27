//! Where a box finds the furniture and the people it is about.

use crate::furniture::ItemId;

/// Which furniture a box is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FurniSource {
    /// What set the trigger off.
    #[default]
    Trigger,
    /// What was picked for the box.
    Picked,
    /// What was picked for the box as the second lot, where it has two.
    SecondPicks,
    /// What a selector finds. There are none yet, and nothing is found.
    Selector,
    /// What came along with a signal. There are none yet, and nothing comes.
    Signal,
}

impl FurniSource {
    /// The source the client knows by a number, if there is one.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Trigger,
            100 => Self::Picked,
            101 => Self::SecondPicks,
            200 => Self::Selector,
            201 => Self::Signal,
            _ => return None,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Trigger => 0,
            Self::Picked => 100,
            Self::SecondPicks => 101,
            Self::Selector => 200,
            Self::Signal => 201,
        }
    }
}

/// Which people a box is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UserSource {
    /// Whoever set the trigger off.
    #[default]
    Trigger,
    /// Whom a bot has walked up to. No trigger here waits for that yet.
    Reached,
    /// Whom somebody has clicked. No trigger here waits for that yet.
    Clicked,
    /// Whom a selector finds. There are none yet, and nobody is found.
    Selector,
    /// Who came along with a signal. There are none yet, and nobody comes.
    Signal,
}

impl UserSource {
    /// The source the client knows by a number, if there is one.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Trigger,
            10 => Self::Reached,
            11 => Self::Clicked,
            200 => Self::Selector,
            201 => Self::Signal,
            _ => return None,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Trigger => 0,
            Self::Reached => 10,
            Self::Clicked => 11,
            Self::Selector => 200,
            Self::Signal => 201,
        }
    }
}

/// The furniture a box is about: where it finds it, and what was picked for it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picks {
    /// Where it finds it.
    pub source: FurniSource,
    /// What was picked, each piece once, in the order it was.
    pub items: Vec<ItemId>,
}
