//! What conditions are set to that ask something about people: who they are, what they do, where they are, and whether
//! they have been let by before.

use super::letters::cut;
use super::selector::{Action, Comparison, Sorts};
use super::setup::{Check, Condition, Quantifier, Setup};
use super::source::{Picks, UserSource};
use super::style::Outfit;
use super::variable::Order;
use crate::room::profile::Gender;

/// What such a condition asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersonCheck {
    /// Whether something is so of people.
    Is {
        /// What.
        what: Quality,
        /// The people.
        users: UserSource,
        /// Whether it has to be so of all of them.
        quantifier: Quantifier,
    },
    /// Whether they are among some others.
    Among(Likeness),
    /// Whether they wear what a box has them wear.
    Dressed {
        /// What.
        outfit: Outfit,
        /// Whether all of them have to.
        quantifier: Quantifier,
    },
    /// Whether whoever set the trigger off has not been let by yet, or not lately.
    Once(Once),
}

/// The sorts of such conditions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PersonKind {
    /// They go by this gender.
    Gender(Gender),
    /// They have rights in the room.
    Entitled,
    /// They have some rank.
    Ranked,
    /// They are in a group.
    Member,
    /// They say something about themselves.
    Motto,
    /// They have got to some level.
    Level,
    /// They do something.
    Does,
    /// They are so far away.
    Near,
    /// They have a tag.
    Tagged,
    /// They are among some others.
    Among,
    /// They wear what a box has them wear.
    Dressed,
    /// They have not been let by for a while.
    Rested,
    /// They never have.
    First,
    /// They have not today.
    Daily,
}

/// Something that can be so of somebody.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quality {
    /// They go by this gender.
    Gender(Gender),
    /// They have rights in the room.
    Entitled,
    /// Their rank compares with another in some way.
    Ranked {
        /// How.
        order: Order,
        /// The other.
        rank: u16,
    },
    /// They are in a group.
    Member {
        /// Whether it is the group by this number, and not that of the room.
        is_other: bool,
        /// Its number. There may be none by it, and then nobody is in it.
        group: i32,
    },
    /// What they say about themselves has this in it, in capitals or not. Nobody has said nothing.
    Motto(String),
    /// They have got to some level.
    Level(LevelCheck),
    /// They do this, or have just done it.
    Does(Action),
    /// They are so far away from the trigger.
    Near(Range),
    /// They have this tag, in capitals or not. Nobody has one without a name.
    Tagged(String),
}

/// How the level somebody has got to compares with another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelCheck {
    /// The other level. It may be one below the first or above the last, where a box was set to go by "at least".
    pub level: u16,
    /// How they have to compare. [`Other`](Order::Other) only comes from boxes that were set long ago, and their form
    /// cannot show it.
    pub order: Order,
    /// A variable whose number was compared once. Nothing goes by it any more.
    pub variable: String,
}

/// How far away somebody is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Range {
    /// Nearer than that, no further, or further.
    pub comparison: Comparison,
    /// How far, in hundredths of a square.
    pub hundredths: u32,
}

/// Whether people are among some others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Likeness {
    /// The people.
    pub users: UserSource,
    /// Whether all of them have to be.
    pub quantifier: Quantifier,
    /// What they have to be, people, bots or pets.
    pub sorts: Sorts,
    /// The others.
    pub among: Company,
    /// Whether only those of them count who go by a name.
    pub is_certain: bool,
    /// The name.
    pub name: String,
}

/// Whom people are compared with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Company {
    /// Those who come from somewhere.
    From(UserSource),
    /// Whoever in the room goes by the name on the form.
    Named,
}

/// Whom a condition lets by, and how often. Those it has are here when they come out of the database or go there. While
/// the room is open it remembers them by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Once {
    /// Everybody, once in so many seconds. That is only remembered while the room is open.
    Rested(u32),
    /// Everybody, once. These have been, by their numbers and the first of them first.
    First(Vec<i32>),
    /// Everybody, once a day. These have been, and on which day since 1970, the first of them first.
    Daily(Vec<(i32, i32)>),
}

impl PersonKind {
    /// Whether the opposite asks of each of several people whether it is not so of them. The others ask whether it is not so
    /// of any, or not of all.
    const fn asks_each(self) -> bool {
        matches!(self, Self::Entitled | Self::Ranked | Self::Near)
    }

    /// The number clients know its form by.
    pub(super) const fn code(self, is_negated: bool) -> i32 {
        match (self, is_negated) {
            (Self::Gender(_), _) | (Self::Entitled, false) => 1_003,
            (Self::Entitled, true) => 1_004,
            (Self::Ranked, _) => 1_015,
            (Self::Member, false) => 10,
            (Self::Member, true) => 21,
            (Self::Motto, _) => 1_010,
            (Self::Level, _) => 44,
            (Self::Does, false) => 32,
            (Self::Does, true) => 33,
            (Self::Near, _) => 1_011,
            (Self::Tagged, false) => 1_008,
            (Self::Tagged, true) => 1_009,
            (Self::Among, false) => 26,
            (Self::Among, true) => 27,
            (Self::Dressed, false) => 49,
            (Self::Dressed, true) => 52,
            (Self::Rested, _) => 1_017,
            (Self::First, _) => 1_018,
            (Self::Daily, _) => 1_019,
        }
    }
}

impl Quality {
    /// The highest rank somebody can be asked to have.
    const TOP_RANK: i32 = 1_000;

    /// How long what people say about themselves may be on a form, in the client's units.
    const MOTTO_LENGTH: usize = 64;

    /// How long a tag may be.
    const TAG_LENGTH: usize = 38;

    /// The nearest rank there can be.
    #[must_use]
    pub fn rank(number: i32) -> u16 {
        u16::try_from(number.clamp(1, Self::TOP_RANK)).unwrap_or(1)
    }

    /// How a rank has to compare, by the client's number. Where it is none it has to be as high at least.
    #[must_use]
    pub const fn order(number: i32) -> Order {
        match number {
            0..=4 => Order::sent(number),
            _ => Order::AtLeast,
        }
    }

    /// What is looked for in what people say about themselves, out of what somebody has typed.
    #[must_use]
    pub fn motto(typed: &str) -> String {
        cut(trimmed(typed), Self::MOTTO_LENGTH)
    }

    /// A tag as boxes know it, out of what somebody has typed. One that ends in a space once it is cut short does not.
    #[must_use]
    pub fn tag(typed: &str) -> String {
        trimmed(&cut(trimmed(typed), Self::TAG_LENGTH)).to_owned()
    }

    const fn kind(&self) -> PersonKind {
        match self {
            Self::Gender(gender) => PersonKind::Gender(*gender),
            Self::Entitled => PersonKind::Entitled,
            Self::Ranked { .. } => PersonKind::Ranked,
            Self::Member { .. } => PersonKind::Member,
            Self::Motto(_) => PersonKind::Motto,
            Self::Level(_) => PersonKind::Level,
            Self::Does(_) => PersonKind::Does,
            Self::Near(_) => PersonKind::Near,
            Self::Tagged(_) => PersonKind::Tagged,
        }
    }
}

/// A text without what the emulator cuts off either end: spaces, and all control characters with them.
pub(super) fn trimmed(text: &str) -> &str {
    text.trim_matches(|c: char| c <= ' ')
}

impl LevelCheck {
    /// The highest level somebody can be asked to have got to.
    pub const TOP: u16 = 10_000;

    /// The nearest level there can be on a form.
    #[must_use]
    pub fn level(number: i32) -> u16 {
        u16::try_from(number.clamp(1, Self::TOP.into())).unwrap_or(1)
    }

    /// How levels have to compare, by the client's number: less, the same or more.
    #[must_use]
    pub const fn order(number: i32) -> Order {
        match number {
            0 | 2 => Order::sent(number),
            _ => Order::Same,
        }
    }
}

impl Default for LevelCheck {
    fn default() -> Self {
        Self {
            level: 1,
            order: Order::Same,
            variable: String::new(),
        }
    }
}

impl Range {
    /// The farthest there is, in squares. No room is as wide as that.
    const FARTHEST: u32 = 1_000_000;

    /// How far somebody has typed, in hundredths and to the nearest of them. What is no number is no distance at all, and
    /// nor is what is less than none.
    #[must_use]
    pub fn typed(text: &str) -> u32 {
        Self::read(trimmed(text)).unwrap_or_default()
    }

    /// Reads digits with a point among them, and the power of ten they are to be taken times after an `e`, if there is one.
    fn read(text: &str) -> Option<u32> {
        /// More digits than this before the point are farther than anything is.
        const MOST: i32 = 20;
        /// And with more than this it is none of the numbers the emulator has.
        const MOST_THERE_ARE: i32 = 310;
        let (text, power) = match text.split_once(['e', 'E']) {
            Some((text, power)) => (text, power.parse::<i32>().ok()?),
            None => (text, 0),
        };
        let (is_below, text) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text.strip_prefix('+').unwrap_or(text)),
        };
        let (whole, rest) = text.split_once('.').unwrap_or((text, ""));
        let digits: String = [whole, rest].concat();
        if digits.is_empty() || !digits.bytes().all(|digit| digit.is_ascii_digit()) {
            return None;
        }
        let significant = digits.trim_start_matches('0');
        if is_below || significant.is_empty() {
            return Some(0);
        }
        // How many of the digits stand before the point, if there are to be hundredths.
        let zeros = i32::try_from(digits.len() - significant.len()).ok()?;
        let before = i32::try_from(whole.len()).ok()? - zeros;
        let before = before.saturating_add(power).saturating_add(2);
        let most = Self::FARTHEST * 100;
        if before > MOST_THERE_ARE {
            return None;
        }
        if before > MOST {
            return Some(most);
        }
        // What is less than half a hundredth is nothing.
        let Ok(before) = usize::try_from(before) else {
            return Some(0);
        };
        let digit = |at: usize| match significant.as_bytes().get(at) {
            Some(digit) => u64::from(digit - b'0'),
            None => 0,
        };
        let hundredths =
            (0..before).try_fold(0_u64, |sum, at| sum.checked_mul(10)?.checked_add(digit(at)));
        let hundredths = hundredths.map(|sum| sum.saturating_add((digit(before) >= 5).into()));
        let hundredths = hundredths.and_then(|sum| u32::try_from(sum).ok());
        Some(hundredths.map_or(most, |hundredths| hundredths.min(most)))
    }

    /// The distance as it is written: `2.5`, or `100`.
    #[must_use]
    pub fn text(self) -> String {
        let (whole, rest) = (
            self.hundredths.div_euclid(100),
            self.hundredths.rem_euclid(100),
        );
        if rest == 0 {
            whole.to_string()
        } else {
            format!("{whole}.{rest:02}")
                .trim_end_matches('0')
                .to_owned()
        }
    }

    /// Whether somebody is so far away who is so many columns and rows from there. No further is as good as just as far.
    pub(crate) fn holds(self, columns: u16, rows: u16) -> bool {
        let square = |number: u64| number * number;
        let away = square(columns.into()) + square(rows.into());
        let (away, far) = (away * 10_000, square(self.hundredths.into()));
        match self.comparison {
            Comparison::Less => away < far,
            Comparison::Equal => away <= far,
            Comparison::Greater => away > far,
        }
    }
}

impl Likeness {
    /// How long a name may be on a form, in the client's units.
    const NAME_LENGTH: usize = 64;

    /// The name somebody has typed.
    #[must_use]
    pub fn name(typed: &str) -> String {
        cut(trimmed(typed), Self::NAME_LENGTH)
    }
}

impl Default for Likeness {
    fn default() -> Self {
        Self {
            users: UserSource::Trigger,
            quantifier: Quantifier::All,
            sorts: Sorts::of(1),
            among: Company::From(UserSource::Trigger),
            is_certain: false,
            name: String::new(),
        }
    }
}

impl Company {
    /// The number the client knows [`Named`](Self::Named) by.
    pub(super) const NAMED: i32 = 101;

    /// The company the client knows by a number. Any other number is for whoever set the trigger off.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        if number == Self::NAMED {
            return Self::Named;
        }
        Self::From(match UserSource::of(number) {
            Some(source) => source,
            None => UserSource::Trigger,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::From(source) => source.number(),
            Self::Named => Self::NAMED,
        }
    }
}

impl Once {
    /// The longest anybody can have to wait, in seconds: a week.
    const LONGEST: i32 = 604_800;

    /// The nearest time there can be to so many seconds.
    #[must_use]
    pub fn seconds(number: i32) -> u32 {
        number.clamp(1, Self::LONGEST).unsigned_abs()
    }

    /// The same with nobody who has been let by.
    pub(super) const fn with_nobody(&self) -> Self {
        match self {
            Self::Rested(seconds) => Self::Rested(*seconds),
            Self::First(_) => Self::First(Vec::new()),
            Self::Daily(_) => Self::Daily(Vec::new()),
        }
    }

    const fn kind(&self) -> PersonKind {
        match self {
            Self::Rested(_) => PersonKind::Rested,
            Self::First(_) => PersonKind::First,
            Self::Daily(_) => PersonKind::Daily,
        }
    }
}

impl Setup {
    /// Whom the box lets by and how often, if it is one that asks that.
    pub(crate) const fn once(&self) -> Option<&Once> {
        match self {
            Self::Condition(Condition {
                check: Check::Person(check),
                ..
            }) => match &**check {
                PersonCheck::Once(once) => Some(once),
                _ => None,
            },
            _ => None,
        }
    }

    /// Takes those out whom the box has let by, for the room remembers them by itself.
    pub(crate) fn take_passed(&mut self) -> Option<Once> {
        let nobody = self.once()?.with_nobody();
        let Self::Condition(condition) = self else {
            return None;
        };
        let nobody = Check::Person(Box::new(PersonCheck::Once(nobody)));
        match std::mem::replace(&mut condition.check, nobody) {
            Check::Person(check) => match *check {
                PersonCheck::Once(once) => Some(once),
                _ => None,
            },
            _ => None,
        }
    }

    /// The same box with those it has let by.
    pub(crate) fn passed(self, once: Once) -> Self {
        match self {
            Self::Condition(condition) => Self::Condition(Condition {
                check: Check::Person(Box::new(PersonCheck::Once(once))),
                ..condition
            }),
            other => other,
        }
    }
}

impl PersonCheck {
    pub(super) fn fresh(kind: PersonKind) -> Self {
        let any = |what| (what, Quantifier::Any);
        let all = |what| (what, Quantifier::All);
        let (what, quantifier) = match kind {
            PersonKind::Gender(gender) => any(Quality::Gender(gender)),
            PersonKind::Entitled => any(Quality::Entitled),
            PersonKind::Ranked => all(Quality::Ranked {
                order: Order::AtLeast,
                rank: 1,
            }),
            PersonKind::Member => all(Quality::Member {
                is_other: false,
                group: 0,
            }),
            PersonKind::Motto => any(Quality::Motto(String::new())),
            PersonKind::Level => all(Quality::Level(LevelCheck::default())),
            PersonKind::Does => all(Quality::Does(Action::Wave)),
            PersonKind::Near => all(Quality::Near(Range::default())),
            PersonKind::Tagged => any(Quality::Tagged(String::new())),
            PersonKind::Among => return Self::Among(Likeness::default()),
            PersonKind::Dressed => {
                return Self::Dressed {
                    outfit: Outfit::default(),
                    quantifier: Quantifier::All,
                };
            }
            PersonKind::Rested => return Self::Once(Once::Rested(1)),
            PersonKind::First => return Self::Once(Once::First(Vec::new())),
            PersonKind::Daily => return Self::Once(Once::Daily(Vec::new())),
        };
        Self::Is {
            what,
            users: UserSource::Trigger,
            quantifier,
        }
    }

    pub(super) const fn kind(&self) -> PersonKind {
        match self {
            Self::Is { what, .. } => what.kind(),
            Self::Among(_) => PersonKind::Among,
            Self::Dressed { .. } => PersonKind::Dressed,
            Self::Once(once) => once.kind(),
        }
    }

    /// Whether its opposite asks of each of several people whether it is not so of them.
    pub(crate) const fn asks_each(&self) -> bool {
        self.kind().asks_each()
    }

    /// The furniture that was picked for it.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::Dressed { outfit, .. } => Some(&outfit.picks),
            _ => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::Dressed { outfit, .. } => Some(&mut outfit.picks),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Quality, Range};
    use crate::furniture::wired::selector::Comparison;

    #[test]
    fn a_distance_is_read_to_the_nearest_hundredth() {
        for (typed, hundredths) in [
            ("0", 0),
            ("2.5", 250),
            (" 3 ", 300),
            ("+3", 300),
            (".5", 50),
            ("1.", 100),
            ("0.004", 0),
            ("0.005", 1),
            ("1.005", 101),
            ("12.345", 1_235),
            ("007.10", 710),
            ("1e2", 10_000),
            ("1E-2", 1),
            ("4e-3", 0),
            ("5e-3", 1),
            ("9.999", 1_000),
            ("-1", 0),
            ("2,5", 0),
            ("0x1", 0),
            ("3d", 0),
            ("", 0),
            (".", 0),
            ("e5", 0),
            ("99999999999999999999999999", 100_000_000),
            ("1e300", 100_000_000),
            ("1e400", 0),
            ("1e-400", 0),
        ] {
            assert_eq!(Range::typed(typed), hundredths, "{typed}");
        }
    }

    #[test]
    fn it_is_written_without_what_says_nothing() {
        let text = |hundredths| {
            let range = Range {
                hundredths,
                ..Range::default()
            };
            range.text()
        };
        assert_eq!(
            [0, 5, 250, 10_000, 101].map(text),
            ["0", "0.05", "2.5", "100", "1.01"]
        );
    }

    #[test]
    fn just_as_far_is_no_further() {
        let holds = |comparison, hundredths| {
            let range = Range {
                comparison,
                hundredths,
            };
            range.holds(3, 4)
        };
        assert!(holds(Comparison::Equal, 500) && !holds(Comparison::Equal, 499));
        assert!(holds(Comparison::Less, 501) && !holds(Comparison::Less, 500));
        assert!(holds(Comparison::Greater, 499) && !holds(Comparison::Greater, 500));
    }

    #[test]
    fn a_tag_that_is_cut_short_does_not_end_in_a_space() {
        let typed = format!("  {} yz", "x".repeat(37));
        assert_eq!(Quality::tag(&typed), "x".repeat(37));
        assert_eq!(Quality::tag(&"x".repeat(50)), "x".repeat(38));
    }
}
