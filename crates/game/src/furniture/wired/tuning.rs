//! What effects are set to that adjust something about the room: the height of furniture, its rollers, dice and the jukebox.

use super::source::{FurniSource, Picks};

/// What such an effect adjusts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TuningKind {
    /// How high furniture is.
    Height,
    /// How fast rollers go.
    Rollers,
    /// What dice show.
    Dice,
    /// What the jukebox plays.
    Music,
}

/// What an effect adjusts about the room, and to what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tuning {
    /// Furniture is at some height, or on top of whatever is there again.
    Height {
        /// The furniture.
        picks: Picks,
        /// The height, in thousandths, which is remembered though it is not to be at one.
        thousandths: u16,
        /// Whether it is to be on top of whatever is there.
        is_back: bool,
    },
    /// Rollers have so many cycles between their turns, or have none at -1.
    Rollers(i8),
    /// Dice are rolled.
    Dice(Picks),
    /// The jukebox plays, or stops.
    Music {
        /// Whether it plays.
        plays: bool,
        /// Which of the discs in it, beginning with none before it. Beyond the last it begins again.
        place: u32,
    },
}

impl Tuning {
    /// The greatest height furniture can be put at, in thousandths.
    const HIGHEST: i32 = 8_000;

    /// What rollers can be set to.
    const PACES: std::ops::RangeInclusive<i32> = -1..=10;

    /// How rollers go unless somebody says otherwise.
    pub const USUAL_PACE: i32 = 2;

    /// The height nearest to so many thousandths.
    #[must_use]
    pub fn thousandths(number: i32) -> u16 {
        u16::try_from(number.clamp(0, Self::HIGHEST)).unwrap_or_default()
    }

    /// The pace of rollers nearest to this.
    #[must_use]
    pub fn pace(number: i32) -> Self {
        let pace = number.clamp(*Self::PACES.start(), *Self::PACES.end());
        Self::Rollers(i8::try_from(pace).unwrap_or_default())
    }

    /// Whether the jukebox plays, and which disc, by the numbers the client has for that.
    #[must_use]
    pub fn music(plays: i32, place: i32) -> Self {
        Self::Music {
            plays: plays != 0,
            place: u32::try_from(place).unwrap_or_default(),
        }
    }

    /// What such an effect is set to that nobody has set.
    #[must_use]
    pub fn fresh(kind: TuningKind) -> Self {
        match kind {
            TuningKind::Height => Self::Height {
                picks: Picks::default(),
                thousandths: 0,
                is_back: false,
            },
            TuningKind::Rollers => Self::pace(Self::USUAL_PACE),
            TuningKind::Dice => Self::Dice(Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            }),
            TuningKind::Music => Self::music(1, 0),
        }
    }

    /// The kind of effect it is for.
    #[must_use]
    pub const fn kind(&self) -> TuningKind {
        match self {
            Self::Height { .. } => TuningKind::Height,
            Self::Rollers(_) => TuningKind::Rollers,
            Self::Dice(_) => TuningKind::Dice,
            Self::Music { .. } => TuningKind::Music,
        }
    }

    /// The furniture that was picked for it, if it is about any.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::Height { picks, .. } | Self::Dice(picks) => Some(picks),
            Self::Rollers(_) | Self::Music { .. } => None,
        }
    }

    /// The same, where it can be changed.
    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::Height { picks, .. } | Self::Dice(picks) => Some(picks),
            Self::Rollers(_) | Self::Music { .. } => None,
        }
    }
}
