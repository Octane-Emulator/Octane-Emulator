//! What boxes are set to that put furniture in a room, take it out or have people get it.

use super::kind::PICKS;
use super::source::{FurniSource, Picks, UserSource};
use super::variable::{Holder, Operand};
use crate::floor::Direction;
use crate::furniture::{Conduct, Definition, ItemId, Nature};

/// What such a box does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SupplyKind {
    /// It puts doubles of furniture in the room, which are gone when the room closes.
    Double,
    /// It takes doubles out again.
    Dissolve,
    /// It has the owner of the room have more furniture, and puts that down.
    Make,
    /// It takes furniture out of the room, and back to whoever owns it.
    Return,
    /// It gives people furniture, or takes it from them.
    Endow,
}

/// What one does, with all it is set to.
#[derive(Debug, Clone, PartialEq)]
pub enum Supply {
    /// Doubles come.
    Double(Doubling),
    /// Doubles go. No furniture can be picked for that, for nobody can pick a double.
    Dissolve(Picks),
    /// New furniture comes.
    Make(Making),
    /// Furniture goes back to its owners.
    Return {
        /// The furniture.
        picks: Picks,
        /// Whether whoever has set it wanted it to be no more. It goes back all the same.
        is_for_good: bool,
    },
    /// People get furniture, or have it no more.
    Endow(Endowing),
}

/// Why such a box could not be set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupplyFault {
    /// There is no such furniture, or it cannot be put on the floor where it has to be.
    Article,
    /// There can be no double of something that was picked.
    Unique,
    /// More was picked than one box can have doubles of.
    TooMuch,
}

impl SupplyFault {
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Article => "Invalid furni",
            Self::Unique => "wiredfurni.error.furni_can_not_be_cloned",
            Self::TooMuch => "Too many furni selected",
        }
    }
}

/// How doubles are put down.
#[derive(Debug, Clone, PartialEq)]
pub struct Doubling {
    /// What there are to be doubles of.
    pub models: Vec<Model>,
    /// Whether they come to where somebody or something is, and not to where the models were.
    pub is_elsewhere: bool,
    /// How high they stand.
    pub height: DoubleHeight,
    /// How many columns further on they come.
    pub columns: i8,
    /// How many rows further on.
    pub rows: i8,
    /// How much higher, in hundredths.
    pub rise: i16,
    /// Whether that somebody or something is a person.
    pub is_at_person: bool,
    /// The people, of whom the first counts.
    pub users: UserSource,
    /// Where the furniture is found, of which the first counts. None is picked for that.
    pub beside: FurniSource,
    /// Whether each of them has a variable.
    pub has_variable: bool,
    /// The box that makes it.
    pub variable: Option<ItemId>,
    /// What that is for them, if a number goes with it.
    pub number: Operand,
}

/// Something there are to be doubles of, as it was when somebody said so.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    /// The piece.
    pub id: ItemId,
    /// What it is, by the number of its article.
    pub article: i32,
    /// Its square: a column, and a row.
    pub square: (i32, i32),
    /// How high it was.
    pub z: f64,
    /// Which way it faced, by its number.
    pub rotation: i32,
    /// Its state, if that was recorded.
    pub state: Option<String>,
}

/// How high doubles stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DoubleHeight {
    /// On top of what is there.
    #[default]
    OnTop,
    /// As high as the models were.
    AsModels,
    /// As high as whoever or whatever they come to.
    AsTarget,
}

impl DoubleHeight {
    /// The one the client knows by a number.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::AsModels,
            2 => Self::AsTarget,
            _ => Self::OnTop,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::OnTop => 0,
            Self::AsModels => 1,
            Self::AsTarget => 2,
        }
    }
}

impl Doubling {
    /// How many doubles one box has at most.
    pub const MOST: usize = PICKS as usize;

    /// The furthest they are put from where they would come.
    const FURTHEST: i32 = 64;

    /// The most they are raised or lowered, in hundredths.
    const HIGHEST: i32 = 8_000;

    /// The number of squares nearest to a number that they can be put from there.
    #[must_use]
    pub fn offset(number: i32) -> i8 {
        let offset = number.clamp(-Self::FURTHEST, Self::FURTHEST);
        i8::try_from(offset).unwrap_or_default()
    }

    /// The height nearest to a number that they can be raised by, in hundredths.
    #[must_use]
    pub fn raised(number: i32) -> i16 {
        let rise = number.clamp(-Self::HIGHEST, Self::HIGHEST);
        i16::try_from(rise).unwrap_or_default()
    }

    /// Whether they go by where somebody or something is.
    #[must_use]
    pub fn needs_target(&self) -> bool {
        self.is_elsewhere || self.height == DoubleHeight::AsTarget
    }

    /// Whether there can be a double of something like this. There is none of what does things by itself, nor of what
    /// has something in it or remembers who has had to do with it.
    #[must_use]
    pub const fn can_be_of(what: &Definition) -> bool {
        !matches!(what.kind.conduct, Conduct::Crack(_))
            && !matches!(
                what.kind.nature,
                Nature::Wired(_)
                    | Nature::Chest(_)
                    | Nature::HighScores
                    | Nature::Space
                    | Nature::Jukebox
                    | Nature::Promise
                    | Nature::MysteryBox
                    | Nature::MysteryKey
            )
    }
}

impl Default for Doubling {
    fn default() -> Self {
        let mut number = Operand::default();
        number.what.holder = Holder::Furni;
        Self {
            models: Vec::new(),
            is_elsewhere: false,
            height: DoubleHeight::OnTop,
            columns: 0,
            rows: 0,
            rise: 0,
            is_at_person: false,
            users: UserSource::Trigger,
            beside: FurniSource::Trigger,
            has_variable: false,
            variable: None,
            number,
        }
    }
}

/// Furniture that is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Making {
    /// What it is, by the number of the article. Zero is nothing yet.
    pub article: i32,
    /// How much of it.
    pub amount: u8,
    /// Whether it comes to a square of its own, and not to that of the box.
    pub is_elsewhere: bool,
    /// That square: a column, and a row. It is remembered either way.
    pub square: (i32, i32),
    /// Which way it is to face.
    pub facing: Direction,
}

impl Making {
    /// The most that is made at once.
    const MOST: i32 = 10;

    /// The amount nearest to a number that can be made at once.
    #[must_use]
    pub fn amount(number: i32) -> u8 {
        u8::try_from(number.clamp(1, Self::MOST)).unwrap_or(1)
    }

    /// A square by the numbers on a form, neither of which is below zero.
    #[must_use]
    pub fn square(column: i32, row: i32) -> (i32, i32) {
        (column.max(0), row.max(0))
    }
}

impl Default for Making {
    fn default() -> Self {
        Self {
            article: 0,
            amount: 1,
            is_elsewhere: false,
            square: (0, 0),
            facing: Direction::North,
        }
    }
}

/// Furniture that people get, or have no more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Endowing {
    /// What it is, by the number of the article. Zero is nothing yet.
    pub article: i32,
    /// How much of it.
    pub amount: u8,
    /// Whether it is taken from them.
    pub is_taken: bool,
    /// The people.
    pub users: UserSource,
}

impl Endowing {
    /// The most that somebody gets at once, or has taken from them.
    const MOST: i32 = 100;

    /// The amount nearest to a number that somebody can get at once.
    #[must_use]
    pub fn amount(number: i32) -> u8 {
        u8::try_from(number.clamp(1, Self::MOST)).unwrap_or(1)
    }
}

impl Default for Endowing {
    fn default() -> Self {
        Self {
            article: 0,
            amount: 1,
            is_taken: false,
            users: UserSource::Trigger,
        }
    }
}

impl Supply {
    pub(super) fn fresh(kind: SupplyKind) -> Self {
        match kind {
            SupplyKind::Double => Self::Double(Doubling::default()),
            SupplyKind::Dissolve => Self::Dissolve(Picks::default()),
            SupplyKind::Make => Self::Make(Making::default()),
            SupplyKind::Return => Self::Return {
                picks: Picks {
                    source: FurniSource::Picked,
                    items: Vec::new(),
                },
                is_for_good: false,
            },
            SupplyKind::Endow => Self::Endow(Endowing::default()),
        }
    }

    pub(super) const fn kind(&self) -> SupplyKind {
        match self {
            Self::Double(_) => SupplyKind::Double,
            Self::Dissolve(_) => SupplyKind::Dissolve,
            Self::Make(_) => SupplyKind::Make,
            Self::Return { .. } => SupplyKind::Return,
            Self::Endow(_) => SupplyKind::Endow,
        }
    }

    /// Whether it is about whoever set the trigger off.
    pub(super) const fn needs_somebody(&self) -> bool {
        matches!(
            self,
            Self::Endow(Endowing {
                users: UserSource::Trigger,
                ..
            })
        )
    }

    /// The furniture that was picked for it, if it is about any. What there are to be doubles of is no longer about the
    /// pieces that were picked, and they may be gone.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::Dissolve(picks) | Self::Return { picks, .. } => Some(picks),
            Self::Double(_) | Self::Make(_) | Self::Endow(_) => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::Dissolve(picks) | Self::Return { picks, .. } => Some(picks),
            Self::Double(_) | Self::Make(_) | Self::Endow(_) => None,
        }
    }
}
