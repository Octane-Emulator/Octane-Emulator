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
    /// What selectors find.
    Selector,
    /// What came along with a signal.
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
    /// Whom a bot has got to that has walked up to them.
    Reached,
    /// Whom somebody has clicked, or about whom they have chosen something in a menu.
    Clicked,
    /// Whom selectors find.
    Selector,
    /// Who came along with a signal.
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

/// Where a box that can be about either finds the people or the furniture it is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// It is about people.
    People(UserSource),
    /// It is about furniture.
    Furni(FurniSource),
}

impl Default for Source {
    fn default() -> Self {
        Self::People(UserSource::Trigger)
    }
}

/// The number the client knows the whole room by.
pub(super) const WHOLE_ROOM: i32 = 900;

/// Whom or what an extra is about, where that can be everybody and everything in the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reach<S> {
    /// All there is in the room.
    #[default]
    Room,
    /// What comes from somewhere.
    From(S),
}

impl Reach<FurniSource> {
    /// The reach the client knows by a number. No furniture is picked for an extra like that, and any
    /// other number is for what set the trigger off.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        if number == WHOLE_ROOM {
            return Self::Room;
        }
        Self::From(match FurniSource::of(number) {
            Some(source @ (FurniSource::Selector | FurniSource::Signal)) => source,
            _ => FurniSource::Trigger,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Room => WHOLE_ROOM,
            Self::From(source) => source.number(),
        }
    }
}

impl Reach<UserSource> {
    /// The reach the client knows by a number. Any other number is for whoever set the trigger off.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        if number == WHOLE_ROOM {
            return Self::Room;
        }
        Self::From(match UserSource::of(number) {
            Some(source @ (UserSource::Selector | UserSource::Signal)) => source,
            _ => UserSource::Trigger,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Room => WHOLE_ROOM,
            Self::From(source) => source.number(),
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
