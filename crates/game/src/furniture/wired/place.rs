//! What conditions about furniture are set to: how far away it is, how high, how much one can see through it, and which
//! state it is in.

use super::letters::cut;
use super::source::{FurniSource, Picks, UserSource};
use super::variable::Order;
use super::{Comparison, Quantifier};
use crate::furniture::ItemId;

/// Which conditions about furniture there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlaceCheckKind {
    /// How far it is from the trigger.
    Near,
    /// Whether several pieces are as high as each other.
    Level,
    /// How high it is.
    High,
    /// How much of it one can see.
    Seen,
    /// Whether some around the trigger is in a state.
    Beside,
    /// Whether people are on some that is in a state.
    Under,
}

/// What a condition asks about furniture.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaceCheck {
    /// How far it is from the trigger.
    Near {
        /// The furniture.
        picks: Picks,
        /// Whether it is to be nearer than that, no further, or further away.
        comparison: Comparison,
        /// How far, in squares.
        radius: Radius,
        /// Whether it has to be so of all of it.
        quantifier: Quantifier,
    },
    /// Whether it is as high as each other, all of it or any two pieces.
    Level {
        /// The furniture.
        picks: Picks,
        /// Whether it has to be so of all of it.
        quantifier: Quantifier,
    },
    /// How high it is.
    High {
        /// The furniture.
        picks: Picks,
        /// How that compares.
        comparison: Comparison,
        /// With which height, in hundredths.
        hundredths: u16,
        /// Whether it has to be so of all of it.
        quantifier: Quantifier,
    },
    /// How much of it whoever set the trigger off can see.
    Seen {
        /// The furniture. What was picked is remembered whatever it is about.
        picks: Picks,
        /// How that compares.
        order: Order,
        /// With how many hundredths of it.
        opacity: u8,
    },
    /// Whether some around the trigger is in a state.
    Beside {
        /// Furniture it has to be like, or none if any will do.
        items: Vec<ItemId>,
        /// The state.
        state: String,
    },
    /// Whether people are on some that is in a state.
    Under {
        /// The furniture.
        picks: Picks,
        /// The people.
        users: UserSource,
        /// Whether all of them have to be.
        quantifier: Quantifier,
        /// The state, or nothing if any will do.
        state: String,
    },
}

/// How far something is, in squares: nothing at least, and to the hundredth.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Radius(f64);

impl Radius {
    /// What somebody has typed. It is nothing if that is no number.
    #[must_use]
    pub fn typed(text: &str) -> Self {
        Self(typed(text))
    }

    /// The same as a number of squares.
    #[must_use]
    pub const fn squares(self) -> f64 {
        self.0
    }

    /// The way it is written down, with no more digits than it needs.
    #[must_use]
    pub fn text(self) -> String {
        self.0.to_string()
    }
}

/// A number somebody has typed, no less than nothing and to the nearest hundredth. It is nothing if they have typed
/// something else.
#[must_use]
pub fn typed(text: &str) -> f64 {
    let text = text.trim_matches(|letter| letter <= ' ');
    let is_number = |letter: u8| letter.is_ascii_digit() || b"+-.eE".contains(&letter);
    let number = Some(text)
        .filter(|text| text.bytes().all(is_number))
        .and_then(|text| text.parse::<f64>().ok())
        .filter(|number| number.is_finite() && *number > 0.0);
    number.map_or(0.0, rounded)
}

/// A number above nothing to the nearest hundredth, up from half way, by how it is written and not by what it is to the
/// last bit.
fn rounded(number: f64) -> f64 {
    let text = number.to_string();
    let Some((whole, rest)) = text.split_once('.').filter(|(_, rest)| rest.len() > 2) else {
        return number;
    };
    let mut digits = rest.bytes().map(|digit| u64::from(digit - b'0'));
    let mut digit = || digits.next().unwrap_or_default();
    let (tenths, hundredths, after) = (digit(), digit(), digit());
    // What has digits after the point is far from being too long for this.
    let whole: u64 = whole.parse().unwrap_or_default();
    let all = whole.saturating_mul(100) + tenths * 10 + hundredths + u64::from(after >= 5);
    let text = format!("{}.{:02}", all.div_euclid(100), all.rem_euclid(100));
    text.parse().unwrap_or(number)
}

/// How many units of a state are compared, as the client counts them.
const LONGEST_STATE: usize = 256;

impl PlaceCheck {
    /// The state somebody has typed.
    #[must_use]
    pub fn state(text: &str) -> String {
        cut(text.trim_matches(|letter| letter <= ' '), LONGEST_STATE)
    }

    /// What such a condition is set to that nobody has set.
    #[must_use]
    pub fn fresh(kind: PlaceCheckKind) -> Self {
        let picks = Picks::default();
        let quantifier = Quantifier::All;
        match kind {
            PlaceCheckKind::Near => Self::Near {
                picks,
                comparison: Comparison::Equal,
                radius: Radius::default(),
                quantifier,
            },
            PlaceCheckKind::Level => Self::Level { picks, quantifier },
            PlaceCheckKind::High => Self::High {
                picks,
                comparison: Comparison::Equal,
                hundredths: 0,
                quantifier,
            },
            PlaceCheckKind::Seen => Self::Seen {
                picks: Picks {
                    source: FurniSource::Picked,
                    items: Vec::new(),
                },
                order: Order::Same,
                opacity: 100,
            },
            PlaceCheckKind::Beside => Self::Beside {
                items: Vec::new(),
                state: String::new(),
            },
            PlaceCheckKind::Under => Self::Under {
                picks,
                users: UserSource::Trigger,
                quantifier,
                state: String::new(),
            },
        }
    }

    /// The kind of condition it is for.
    #[must_use]
    pub const fn kind(&self) -> PlaceCheckKind {
        match self {
            Self::Near { .. } => PlaceCheckKind::Near,
            Self::Level { .. } => PlaceCheckKind::Level,
            Self::High { .. } => PlaceCheckKind::High,
            Self::Seen { .. } => PlaceCheckKind::Seen,
            Self::Beside { .. } => PlaceCheckKind::Beside,
            Self::Under { .. } => PlaceCheckKind::Under,
        }
    }

    /// The furniture that was picked for it.
    pub(super) const fn items(&self) -> &Vec<ItemId> {
        match self {
            Self::Near { picks, .. }
            | Self::Level { picks, .. }
            | Self::High { picks, .. }
            | Self::Seen { picks, .. }
            | Self::Under { picks, .. } => &picks.items,
            Self::Beside { items, .. } => items,
        }
    }

    /// The same, where it can be changed.
    pub(super) const fn items_mut(&mut self) -> &mut Vec<ItemId> {
        match self {
            Self::Near { picks, .. }
            | Self::Level { picks, .. }
            | Self::High { picks, .. }
            | Self::Seen { picks, .. }
            | Self::Under { picks, .. } => &mut picks.items,
            Self::Beside { items, .. } => items,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{PlaceCheck, Radius};

    #[test]
    fn what_is_typed_is_rounded_by_how_it_is_written() {
        for (typed, right) in [
            ("2.345", "2.35"),
            ("2.344", "2.34"),
            ("1.005", "1.01"),
            ("9.995", "10"),
            (" 7.10 ", "7.1"),
            ("1e2", "100"),
            ("1E-3", "0"),
            (".5", "0.5"),
            ("5.", "5"),
            ("+4", "4"),
            ("12345678.125", "12345678.13"),
        ] {
            assert_eq!(Radius::typed(typed).text(), right, "{typed:?}");
        }
    }

    #[test]
    fn what_is_no_number_is_nothing() {
        for typed in [
            "", " ", "x", "-3", "1,5", "0x3", "NaN", "inf", "infinity", "1e999", "\u{a0}1",
        ] {
            assert_eq!(Radius::typed(typed), Radius::default(), "{typed:?}");
        }
    }

    #[test]
    fn only_so_much_of_a_state_counts() {
        assert_eq!(PlaceCheck::state("\t On\n"), "On");
        assert_eq!(PlaceCheck::state(&"x".repeat(300)).len(), 256);
        assert_eq!(PlaceCheck::state("\u{a0}1"), "\u{a0}1");
    }
}
