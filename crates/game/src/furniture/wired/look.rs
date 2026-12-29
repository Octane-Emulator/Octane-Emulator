//! What effects are set to that change how furniture and people look to others: how much one can see of them, and how
//! they shine.

use super::source::{FurniSource, Picks, UserSource};
use crate::furniture::ItemId;

/// What such an effect changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LookKind {
    /// How much one can see of something.
    Veil,
    /// How it shines.
    Glow,
}

/// What is wrong with the form of such an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookFault {
    /// There are fewer numbers on it than there have to be.
    Numbers(LookKind),
    /// Something was picked that is not there.
    Missing,
}

impl LookFault {
    /// What whoever filled in the form is told.
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Numbers(LookKind::Veil) => "Invalid opacity effect data",
            Self::Numbers(LookKind::Glow) => "Invalid highlight effect data",
            Self::Missing => "Selected furni not found",
        }
    }
}

/// What an effect does with how something looks, and to whom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// How it is to look.
    pub becomes: Appearance,
    /// The furniture. What was picked is remembered whatever it is about.
    pub furni: Picks,
    /// Who sees it.
    pub seen_by: Audience,
    /// Whether it is about people: they shine along with the furniture, and are seen less in its place.
    pub is_of_people: bool,
    /// Which people.
    pub people: UserSource,
}

/// Who sees what an effect has done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Audience {
    /// Whether everybody does, those included who come later.
    pub is_everybody: bool,
    /// Who does otherwise.
    pub users: UserSource,
}

/// How something is to look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    /// So much of it is not seen.
    Veiled {
        /// How little.
        veil: Veil,
        /// How many seconds it takes to come to be like that, or 0 if nobody has said.
        seconds: u8,
    },
    /// It shines.
    Glows(Glow),
}

/// How little one sees of something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Veil {
    /// How many hundredths of it one does not see.
    pub transparency: u8,
    /// Whether clicks go through it.
    pub lets_clicks_through: bool,
    /// How clients draw it on its way there, by their number. At 0 there is no way.
    pub easing: u8,
}

/// The greatest number there is for how something is drawn on its way.
const MOST_EASING: i32 = 4;

/// The hundredths of a whole.
const WHOLE: i32 = 100;

/// A number as near as can be to one from nothing to the most there may be of it.
fn within(number: i32, most: i32) -> u8 {
    u8::try_from(number.clamp(0, most)).unwrap_or_default()
}

/// So many hundredths, as near as can be.
#[must_use]
pub(crate) fn hundredths_of_whole(number: i32) -> u8 {
    within(number, WHOLE)
}

impl Veil {
    /// One with numbers as near to these as can be.
    #[must_use]
    pub fn new(transparency: i32, lets_clicks_through: bool, easing: i32) -> Self {
        Self {
            transparency: hundredths_of_whole(transparency),
            lets_clicks_through,
            easing: within(easing, MOST_EASING),
        }
    }

    /// How many hundredths one sees.
    #[must_use]
    pub fn opacity(self) -> u8 {
        hundredths_of_whole(WHOLE).saturating_sub(self.transparency)
    }

    /// Whether something with it looks as if it had none.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.transparency == 0 && !self.lets_clicks_through
    }
}

/// The ways something shines, by the client's numbers. What is darkened does so in black, and what is brightened in white,
/// and that comes and goes.
const DARKENED: u8 = 2;
const BRIGHTENED: u8 = 4;
const MOST_STYLES: i32 = 5;

/// The brightest colour, which is white.
const WHITE: i32 = 0xFF_FFFF;

/// How something shines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Glow {
    style: u8,
    strength: u8,
    colour: u32,
    pulses: bool,
    easing: u8,
}

impl Default for Glow {
    fn default() -> Self {
        Self::new([0, 50, WHITE, 0, 0])
    }
}

impl Glow {
    /// That something does not shine, as clients are told it.
    pub(crate) const NONE: Self = Self {
        style: 0,
        strength: 0,
        colour: 0,
        pulses: false,
        easing: 0,
    };

    /// A glow with numbers as near to these as there can be: the way it shines, how strongly, its colour, whether it comes
    /// and goes, and how clients draw it on its way there.
    #[must_use]
    pub fn new([style, strength, colour, pulse, easing]: [i32; 5]) -> Self {
        let style = within(style, MOST_STYLES);
        let colour = match style {
            DARKENED => 0,
            BRIGHTENED => WHITE,
            _ => colour.clamp(0, WHITE),
        };
        Self {
            style,
            strength: hundredths_of_whole(strength),
            colour: colour.unsigned_abs(),
            pulses: pulse > 0 || style == BRIGHTENED,
            easing: within(easing, MOST_EASING),
        }
    }

    /// The numbers it is written down by, in the same order.
    #[must_use]
    pub fn numbers(self) -> [i32; 5] {
        [
            self.style.into(),
            self.strength.into(),
            i32::try_from(self.colour).unwrap_or(WHITE),
            self.pulses.into(),
            self.easing.into(),
        ]
    }

    /// Whether nothing is seen of it.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.strength == 0
    }

    /// The same as clients are told it. The form has only half of how strongly something is brightened.
    #[must_use]
    pub(crate) fn told(self) -> [i32; 5] {
        let [style, strength, colour, pulses, easing] = self.numbers();
        let strength = if self.style == BRIGHTENED {
            (strength * 2).min(WHOLE)
        } else {
            strength
        };
        [style, strength, colour, pulses, easing]
    }
}

impl Appearance {
    /// The longest something can take to come to look like that, in seconds.
    const LONGEST: i32 = 10;

    /// The number of seconds nearest to this.
    #[must_use]
    pub fn seconds(number: i32) -> u8 {
        within(number, Self::LONGEST)
    }
}

/// How many thousandths of a second it takes to come to look otherwise if nobody has said.
const USUAL_TIME: i32 = 400;

/// How long something takes to be seen more or less, in thousandths of a second.
pub(crate) fn time_for(veil: Veil, seconds: u8) -> i32 {
    match (veil.easing, seconds) {
        (0, _) => 0,
        (_, 0) => USUAL_TIME,
        (_, seconds) => i32::from(seconds) * 1_000,
    }
}

impl Look {
    /// What such an effect is set to that nobody has set.
    #[must_use]
    pub fn fresh(kind: LookKind) -> Self {
        Self {
            becomes: match kind {
                LookKind::Veil => Appearance::Veiled {
                    veil: Veil::default(),
                    seconds: 0,
                },
                LookKind::Glow => Appearance::Glows(Glow::default()),
            },
            furni: Picks {
                source: FurniSource::Picked,
                items: Vec::new(),
            },
            seen_by: Audience::default(),
            is_of_people: false,
            people: UserSource::Trigger,
        }
    }

    /// The kind of effect it is for.
    #[must_use]
    pub const fn kind(&self) -> LookKind {
        match self.becomes {
            Appearance::Veiled { .. } => LookKind::Veil,
            Appearance::Glows(_) => LookKind::Glow,
        }
    }

    /// Whether it does nothing if nobody has set the trigger off.
    pub(super) const fn needs_somebody(&self) -> bool {
        let is_seen_by_them =
            !self.seen_by.is_everybody && matches!(self.seen_by.users, UserSource::Trigger);
        let is_about_them = self.is_of_people
            && matches!(self.people, UserSource::Trigger)
            // Furniture shines without them.
            && matches!(self.becomes, Appearance::Veiled { .. });
        is_seen_by_them || is_about_them
    }

    /// The furniture that was picked, as the form has it: by its numbers.
    pub(super) fn picked_in_order(&self) -> Vec<ItemId> {
        let mut items = self.furni.items.clone();
        items.sort_unstable();
        items
    }
}

#[cfg(test)]
mod tests {
    use super::{Glow, Look, LookKind, Veil, time_for};
    use crate::furniture::wired::UserSource;

    #[test]
    fn what_is_darkened_is_black_and_what_is_brightened_white() {
        assert_eq!(Glow::new([2, 60, 255, 1, 0]).numbers(), [2, 60, 0, 1, 0]);
        let brightened = Glow::new([4, 38, 255, 0, 1]);
        assert_eq!(brightened.numbers(), [4, 38, 0xFF_FFFF, 1, 1]);
        assert_eq!(brightened.told(), [4, 76, 0xFF_FFFF, 1, 1]);
        assert_eq!(Glow::new([4, 80, 0, 0, 0]).told()[1], 100);
        assert_eq!(Glow::new([1, 38, 0, 0, 0]).told()[1], 38);
    }

    #[test]
    fn numbers_of_a_glow_are_as_near_as_can_be() {
        let most = Glow::new([9, 101, 16_777_216, 9, 9]);
        assert_eq!(most.numbers(), [5, 100, 0xFF_FFFF, 1, 4]);
        assert_eq!(Glow::new([-1; 5]), Glow::NONE);
    }

    #[test]
    fn it_takes_time_only_if_it_is_drawn_on_its_way() {
        let veil = |easing| Veil::new(40, false, easing);
        assert_eq!(time_for(veil(0), 3), 0);
        assert_eq!(time_for(veil(1), 0), 400);
        assert_eq!(time_for(veil(4), 3), 3_000);
        assert_eq!(veil(0).opacity(), 60);
    }

    #[test]
    fn furniture_shines_without_the_people_who_were_to() {
        let look = |kind| {
            let mut look = Look::fresh(kind);
            look.is_of_people = true;
            look.seen_by.is_everybody = true;
            look
        };
        assert!(look(LookKind::Veil).needs_somebody());
        assert!(!look(LookKind::Glow).needs_somebody());
        let mut signalled = look(LookKind::Veil);
        signalled.people = UserSource::Signal;
        assert!(!signalled.needs_somebody());
        assert!(Look::fresh(LookKind::Glow).needs_somebody());
    }
}
