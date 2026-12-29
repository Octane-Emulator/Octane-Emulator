//! What boxes are set to that have something find its own way to something else: furniture, or people who are shown
//! around.

use super::source::{FurniSource, Picks, UserSource};

/// What finds its way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ApproachKind {
    /// Furniture does.
    Furniture,
    /// People do, while wired shows them around.
    People,
}

/// What finds its way to what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Approach {
    /// Furniture goes up to people or to other furniture, by the best way there is.
    Furniture(Errand),
    /// People walk to furniture, each to one piece of it.
    People {
        /// The furniture.
        picks: Picks,
        /// The people.
        users: UserSource,
    },
}

/// Furniture that goes up to somebody or something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errand {
    /// The furniture.
    pub picks: Picks,
    /// Whether it goes to people.
    pub to_people: bool,
    /// The people. It goes to one of them.
    pub users: UserSource,
    /// The other furniture. It goes to one piece of it.
    pub onto: Picks,
    /// How many squares it goes at most each time.
    pub squares: u8,
}

/// Why such a box could not be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApproachFault {
    /// Furniture cannot go that far, or not to that.
    Distance,
    /// The effect cannot wait for less than half a second.
    Delay,
}

impl ApproachFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Distance => "wiredfurni.error.move_towards.distance",
            Self::Delay => "Delay too long",
        }
    }
}

impl Errand {
    /// The most squares furniture goes at once.
    const FURTHEST: i32 = 100;

    /// So many squares, if furniture can go that far at once.
    #[must_use]
    pub fn squares(number: i32) -> Option<u8> {
        let squares = u8::try_from(number).ok();
        squares.filter(|_| (1..=Self::FURTHEST).contains(&number))
    }

    /// The nearest to so many that it can.
    #[must_use]
    pub fn nearest(number: i32) -> u8 {
        u8::try_from(number.clamp(1, Self::FURTHEST)).unwrap_or(1)
    }
}

impl Default for Errand {
    fn default() -> Self {
        let picked = Picks {
            source: FurniSource::Picked,
            items: Vec::new(),
        };
        Self {
            picks: picked.clone(),
            to_people: false,
            users: UserSource::Trigger,
            onto: picked,
            squares: 1,
        }
    }
}

impl Approach {
    pub(super) fn fresh(kind: ApproachKind) -> Self {
        match kind {
            ApproachKind::Furniture => Self::Furniture(Errand::default()),
            ApproachKind::People => Self::People {
                picks: Picks {
                    source: FurniSource::Picked,
                    items: Vec::new(),
                },
                users: UserSource::Trigger,
            },
        }
    }

    pub(super) const fn kind(&self) -> ApproachKind {
        match self {
            Self::Furniture(_) => ApproachKind::Furniture,
            Self::People { .. } => ApproachKind::People,
        }
    }

    /// Whether it is about whoever set the trigger off.
    pub(super) const fn needs_somebody(&self) -> bool {
        match self {
            Self::Furniture(errand) => {
                errand.to_people && matches!(errand.users, UserSource::Trigger)
            }
            Self::People { users, .. } => matches!(users, UserSource::Trigger),
        }
    }

    /// The furniture that was picked for it.
    pub(super) fn picks(&self) -> impl Iterator<Item = &Picks> {
        let (first, second) = match self {
            Self::Furniture(errand) => (&errand.picks, Some(&errand.onto)),
            Self::People { picks, .. } => (picks, None),
        };
        std::iter::once(first).chain(second)
    }

    pub(super) fn picks_mut(&mut self) -> impl Iterator<Item = &mut Picks> {
        let (first, second) = match self {
            Self::Furniture(errand) => (&mut errand.picks, Some(&mut errand.onto)),
            Self::People { picks, .. } => (picks, None),
        };
        std::iter::once(first).chain(second)
    }
}
