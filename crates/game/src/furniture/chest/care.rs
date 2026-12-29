//! How the owner of a chest has set it.

use super::preview::Preview;

/// How long the name of a chest can be, and what is said of it.
const NAME_LENGTH: usize = 30;
const DESCRIPTION_LENGTH: usize = 200;

/// How a chest is set.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Care {
    /// What it is called.
    pub name: String,
    /// What is said of it.
    pub description: String,
    /// What people may do who are not its owner.
    pub access: Access,
    /// When its lid is open.
    pub lid: Lid,
    /// Of what its owner is told.
    pub alerts: Alerts,
    /// Its lock.
    pub lock: Lock,
    /// Whether wired may do something with it. Once it may, it always may.
    pub answers_wired: bool,
    /// What it shows of what is in it.
    pub preview: Preview,
    /// How much it is to keep, or as much as there is room for.
    pub keeps_at_most: Option<i32>,
}

/// What people may do who are not the owner of a chest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    /// Whether everybody may look into it.
    pub everybody_looks: bool,
    /// Whether everybody may put something in, be it locked or not.
    pub everybody_gives: bool,
}

impl Default for Access {
    fn default() -> Self {
        Self {
            everybody_looks: true,
            everybody_gives: false,
        }
    }
}

/// The lock of a chest, which keeps everybody but its owner from taking something out, and wired as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Lock {
    /// Whether it is locked.
    pub is_locked: bool,
    /// Whether it locks when its owner leaves the room.
    pub locks_itself: bool,
}

/// When the lid of a chest is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lid {
    /// While somebody looks into it.
    #[default]
    WhileLookedInto,
    /// Always.
    Open,
    /// Never.
    Shut,
    /// When wired opens it, by its state.
    ByWired,
}

impl Lid {
    /// The one a client knows by this number, if there is any.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::WhileLookedInto,
            1 => Self::Open,
            2 => Self::Shut,
            3 => Self::ByWired,
            _ => return None,
        })
    }

    /// The number a client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::WhileLookedInto => 0,
            Self::Open => 1,
            Self::Shut => 2,
            Self::ByWired => 3,
        }
    }
}

/// Something the owner of a chest can be told of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    /// It has become full.
    Full,
    /// Somebody has put something in.
    Given,
    /// Somebody has taken something out.
    Taken,
    /// It has become empty.
    Empty,
    /// Wired has given something away.
    ByWired,
}

impl Alert {
    /// All there are, in the order clients send them.
    pub const ALL: [Self; 5] = [
        Self::Full,
        Self::Given,
        Self::Taken,
        Self::Empty,
        Self::ByWired,
    ];

    /// The number a client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Full => 0,
            Self::Given => 1,
            Self::Taken => 2,
            Self::Empty => 3,
            Self::ByWired => 4,
        }
    }

    const fn mark(self) -> u8 {
        1 << self.number()
    }
}

/// Of what the owner of a chest is told, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Alerts {
    marks: u8,
    /// When they are told of it.
    pub when: Watch,
}

/// When the owner of a chest is told of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Watch {
    /// Always.
    #[default]
    Always,
    /// While they are not in the room.
    FromAfar,
    /// Never. No client asks for that, but the database may.
    Never,
}

impl Watch {
    /// The one with this number.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            0 => Self::Always,
            1 => Self::FromAfar,
            _ => Self::Never,
        }
    }

    /// Its number.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Always => 0,
            Self::FromAfar => 1,
            Self::Never => 2,
        }
    }
}

impl Alerts {
    /// These, each if the one beside it in [`Alert::ALL`] is wanted.
    #[must_use]
    pub fn new(wanted: [bool; 5], when: Watch) -> Self {
        let wanted = Alert::ALL.into_iter().zip(wanted);
        let marks = wanted.filter(|(_, is_wanted)| *is_wanted);
        Self {
            marks: marks.fold(0, |marks, (alert, _)| marks | alert.mark()),
            when,
        }
    }

    /// Whether they are told of this.
    #[must_use]
    pub const fn has(self, alert: Alert) -> bool {
        self.marks & alert.mark() != 0
    }
}

/// How somebody wants a chest to be set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    /// What it is to be called.
    pub name: String,
    /// What is to be said of it.
    pub description: String,
    /// What other people may do.
    pub access: Access,
    /// When its lid is to be open, by the client's number.
    pub lid: i32,
    /// What it is to show.
    pub preview: Preview,
    /// Whether wired is to do something with it.
    pub answers_wired: bool,
}

impl Plan {
    /// Cuts off what is too long.
    pub fn shorten(&mut self) {
        for (text, length) in [
            (&mut self.name, NAME_LENGTH),
            (&mut self.description, DESCRIPTION_LENGTH),
        ] {
            let mut units = 0_usize;
            text.retain(|sign| {
                units = units.saturating_add(sign.len_utf16());
                units <= length
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Access, Alert, Alerts, Lid, Plan, Watch};
    use crate::furniture::chest::preview::Preview;

    #[test]
    fn an_owner_is_told_of_what_they_want() {
        let alerts = Alerts::new([true, false, false, true, false], Watch::FromAfar);
        let told = Alert::ALL.map(|alert| alerts.has(alert));
        assert_eq!(told, [true, false, false, true, false]);
        assert_eq!(
            [0, 3, 4].map(Lid::of),
            [Some(Lid::WhileLookedInto), Some(Lid::ByWired), None]
        );
    }

    #[test]
    fn names_have_an_end() {
        let mut plan = Plan {
            name: "è".repeat(40),
            description: "😀".repeat(150),
            access: Access::default(),
            lid: 0,
            preview: Preview::default(),
            answers_wired: false,
        };
        plan.shorten();
        assert_eq!(plan.name.chars().count(), 30);
        assert_eq!(plan.description.chars().count(), 100);
    }
}
