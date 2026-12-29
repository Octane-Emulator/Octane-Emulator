//! What boxes write down for whoever builds with them.

use super::letters::cut;
use super::source::UserSource;

/// How grave something is that is written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogLevel {
    /// It is as it should be.
    #[default]
    Note,
    /// Somebody should look at it.
    Warning,
    /// It has gone wrong.
    Error,
    /// It is only of use to whoever looks for a mistake.
    Trace,
}

impl LogLevel {
    /// The level clients know by a number, if there is one.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Note,
            1 => Self::Warning,
            2 => Self::Error,
            3 => Self::Trace,
            _ => return None,
        })
    }

    /// The number clients know it by.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Note => 0,
            Self::Warning => 1,
            Self::Error => 2,
            Self::Trace => 3,
        }
    }

    /// What they call it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Note => "INFO",
            Self::Warning => "WARNING",
            Self::Error => "ERROR",
            Self::Trace => "DEBUG",
        }
    }
}

/// What a box writes down.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Note {
    /// What it says. Something can be written into it, as into a message.
    pub text: String,
    /// How grave it is.
    pub level: LogLevel,
    /// Whose names come after it.
    pub users: UserSource,
    /// Whether it is written down when the conditions are not met.
    pub is_negative: bool,
}

impl Note {
    /// How long what is typed may be, in the client's units.
    const LONGEST: usize = 400;

    /// How long a line may be with everything that is written into it.
    const LONGEST_LINE: usize = 1_000;

    /// One that says nothing yet.
    pub(super) fn fresh(is_negative: bool) -> Self {
        Self {
            is_negative,
            ..Self::default()
        }
    }

    /// As much as there can be of what somebody has typed, if there is anything.
    pub(super) fn typed(text: &str) -> Option<String> {
        let text = text.trim_matches(|letter: char| letter <= ' ');
        (!text.is_empty()).then(|| cut(text, Self::LONGEST))
    }

    /// As much as there can be of a line.
    pub(crate) fn line(text: &str) -> String {
        cut(text, Self::LONGEST_LINE)
    }
}
