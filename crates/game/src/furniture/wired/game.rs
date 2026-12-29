//! What boxes about games are set to: who is put in which team, who gets points, and what clocks are to do.

use super::gift::GiftLimits;
use super::source::{Picks, UserSource};
use super::variable::Order;
use super::{Comparison, Quantifier};
use crate::furniture::{ItemId, TeamColour};

/// A game that is played in teams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sport {
    /// Battle Banzai.
    Banzai,
    /// Freeze.
    Freeze,
    /// The game that wired has of its own, which has no field, no gates and no rules but those of the boxes. A round of
    /// it begins anew whenever any clock is started.
    Wired,
}

impl Sport {
    /// The one the client knows by a number. Any other number is for that of wired.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Banzai,
            2 => Self::Freeze,
            _ => Self::Wired,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Wired => 0,
            Self::Banzai => 1,
            Self::Freeze => 2,
        }
    }
}

/// A team as boxes know it, by its number and by a name that is written down.
///
/// Zero is none, or any. There are numbers for ten more that no game has, and a box that is set to one of those is about
/// a team nobody is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Side(u8);

/// What the emulator calls them, by their numbers.
const SIDES: [&str; 15] = [
    "NONE", "RED", "GREEN", "BLUE", "YELLOW", "ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX",
    "SEVEN", "EIGHT", "NINE", "TEN",
];

impl Side {
    /// None of them, or any.
    pub const NONE: Self = Self(0);

    /// The red one, which boxes are about until somebody chooses another.
    pub const RED: Self = Self(1);

    /// The one of a number, if there is one.
    #[must_use]
    pub fn of(number: i32) -> Option<Self> {
        let number = u8::try_from(number).ok()?;
        (usize::from(number) < SIDES.len()).then_some(Self(number))
    }

    /// The one of a number, if a game has it.
    #[must_use]
    pub fn played(number: i32) -> Option<Self> {
        Self::of(number).filter(|side| side.colour().is_some())
    }

    /// The one that is written down by a name, if there is one.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let number = SIDES.iter().position(|&side| side == name)?;
        u8::try_from(number).ok().map(Self)
    }

    /// Its number.
    #[must_use]
    pub fn number(self) -> i32 {
        self.0.into()
    }

    /// The name it is written down by.
    #[must_use]
    pub fn name(self) -> &'static str {
        SIDES.get(usize::from(self.0)).copied().unwrap_or("NONE")
    }

    /// The colour it has, if a game has it.
    #[must_use]
    pub const fn colour(self) -> Option<TeamColour> {
        Some(match self.0 {
            1 => TeamColour::Red,
            2 => TeamColour::Green,
            3 => TeamColour::Blue,
            4 => TeamColour::Yellow,
            _ => return None,
        })
    }
}

/// What is wrong with the form of a box about games.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameFault {
    /// So many points are not given at once.
    Score,
    /// Nor to a team.
    TeamScore,
    /// No game has that team. Whoever fills in the form is told nothing.
    Side,
    /// Something was picked that is no clock such a box can do something with.
    Clock,
}

impl GameFault {
    /// What whoever filled in the form is told, if anything.
    pub(super) const fn text(self) -> Option<&'static str> {
        Some(match self {
            Self::Score => "Score is invalid",
            Self::TeamScore => "Points is invalid",
            Self::Side => return None,
            Self::Clock => "wiredfurni.error.require_counter_furni",
        })
    }
}

/// How it is settled which team people are put in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Choice {
    /// It is the one that was chosen.
    #[default]
    Chosen,
    /// It is the one with the fewest in it.
    Smallest,
    /// It is any, for each of them.
    Random,
}

impl Choice {
    /// The one the client knows by a number. Any other number is for the one that was chosen.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Smallest,
            2 => Self::Random,
            _ => Self::Chosen,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Chosen => 0,
            Self::Smallest => 1,
            Self::Random => 2,
        }
    }
}

/// People who are put in a team.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Enlisting {
    /// The team that was chosen, which is remembered though another way to settle it is.
    pub side: Side,
    /// The game it is of.
    pub sport: Sport,
    /// How it is settled which team it is.
    pub choice: Choice,
    /// The people.
    pub users: UserSource,
}

impl Default for Enlisting {
    fn default() -> Self {
        Self {
            side: Side::RED,
            sport: Sport::Wired,
            choice: Choice::Chosen,
            users: UserSource::Trigger,
        }
    }
}

/// Points that are given, or taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reward {
    /// How many.
    pub points: i32,
    /// Whether they are taken.
    pub is_taken: bool,
    /// How often in one round somebody gets them, or 0 if there is no end to it.
    pub times: u8,
}

impl Reward {
    /// The most that can be given at once.
    pub const MOST: i32 = 1_000;

    /// The number nearest to this of how often they can be had.
    #[must_use]
    pub fn times(number: i32) -> u8 {
        u8::try_from(number.clamp(0, 10)).unwrap_or_default()
    }

    /// What is given, which is less than nothing if it is taken.
    #[must_use]
    pub const fn sum(self) -> i32 {
        if self.is_taken {
            self.points.saturating_neg()
        } else {
            self.points
        }
    }
}

/// What a clock is told to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockOrder {
    /// To begin a round of the games.
    #[default]
    Start,
    /// To end it.
    Stop,
    /// To end it, and to have the time on it that it starts from.
    Reset,
    /// To stand still.
    Pause,
    /// To go on.
    Resume,
}

impl ClockOrder {
    /// The one the client knows by a number. Any other number is for starting.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Stop,
            2 => Self::Reset,
            3 => Self::Pause,
            4 => Self::Resume,
            _ => Self::Start,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Start => 0,
            Self::Stop => 1,
            Self::Reset => 2,
            Self::Pause => 3,
            Self::Resume => 4,
        }
    }
}

/// How the time on a clock that counts up is changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClockShift {
    /// It is later by so much.
    More,
    /// It is earlier by so much.
    Less,
    /// It is this.
    #[default]
    To,
}

impl ClockShift {
    /// The one the client knows by a number. Any other number is for setting it.
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            0 => Self::More,
            1 => Self::Less,
            _ => Self::To,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::More => 0,
            Self::Less => 1,
            Self::To => 2,
        }
    }
}

/// A time on a clock, to the half second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reading {
    /// The minutes.
    pub minutes: u8,
    /// The half seconds beyond that.
    pub halves: u8,
}

/// How many half seconds there are in a minute.
const HALVES: i32 = 120;

impl Reading {
    /// The time nearest to so many minutes, and so many half seconds beyond that.
    #[must_use]
    pub fn new(minutes: i32, halves: i32) -> Self {
        Self {
            minutes: u8::try_from(minutes.clamp(0, 99)).unwrap_or_default(),
            halves: u8::try_from(halves.clamp(0, HALVES - 1)).unwrap_or_default(),
        }
    }

    /// The same as forms have it: seconds, minutes, and whether there is half a second more.
    #[must_use]
    pub fn sent(seconds: i32, minutes: i32, half: i32) -> Self {
        // What is too much for twice of it comes to be below zero.
        let halves = seconds.max(0).wrapping_mul(2);
        Self::new(minutes, halves.wrapping_add((half == 1).into()))
    }

    /// The seconds, the minutes, and half a second more or none, as forms have them.
    #[must_use]
    pub fn numbers(self) -> [i32; 3] {
        let halves = i32::from(self.halves);
        [
            halves.div_euclid(2),
            self.minutes.into(),
            halves.rem_euclid(2),
        ]
    }

    /// All of it in half seconds.
    #[must_use]
    pub fn in_halves(self) -> i32 {
        i32::from(self.minutes) * HALVES + i32::from(self.halves)
    }
}

/// How a team is to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// It has so many points.
    Score {
        /// How that compares.
        comparison: Comparison,
        /// With how many.
        points: i32,
    },
    /// It has this place.
    Place(u8),
}

/// A question of how a team does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contest {
    /// The team, or the one that people are in if it is none.
    pub side: Side,
    /// How it is to do.
    pub is: Standing,
    /// The people.
    pub users: UserSource,
    /// Whether the teams of all of them have to.
    pub quantifier: Quantifier,
}

impl Contest {
    /// The question nobody has asked yet: whether the red team is first, or has no points.
    const fn fresh(is_of_place: bool) -> Self {
        Self {
            side: Side::RED,
            is: if is_of_place {
                Standing::Place(1)
            } else {
                Standing::Score {
                    comparison: Comparison::Equal,
                    points: 0,
                }
            },
            users: UserSource::Trigger,
            quantifier: Quantifier::All,
        }
    }

    /// The most points there can be a question of.
    pub const MOST: i32 = 1_000_000;

    /// The team its form knows by a number: any other than those there are is the red one.
    #[must_use]
    pub fn side(number: i32) -> Side {
        Side::of(number)
            .filter(|side| side.0 <= 4)
            .unwrap_or(Side::RED)
    }

    /// The place its form knows by a number, which is the first if there is no such place.
    #[must_use]
    pub fn place(number: i32) -> u8 {
        let place = u8::try_from(number).ok();
        place.filter(|place| (1..=4).contains(place)).unwrap_or(1)
    }
}

/// What an effect does in the games of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayKind {
    /// People are put in a team.
    Enlist,
    /// They are taken out of theirs.
    Discharge {
        /// Whether that is everybody, unless somebody else is said.
        is_for_all: bool,
    },
    /// They get points.
    Reward {
        /// Whether its form says that one can choose who. All that go by other names do not, though one can.
        says_who: bool,
    },
    /// A team gets points.
    RewardTeam,
    /// Clocks do something.
    OrderClock,
    /// There is another time on them.
    ShiftClock,
    /// People get points on the boards for the best scores.
    RaiseHighScores,
    /// Those boards are wiped.
    WipeHighScores,
}

/// What an effect does in the games of a room, and with what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Play {
    /// People are put in a team.
    Enlist(Enlisting),
    /// They are taken out of whatever they play.
    Discharge {
        /// The people.
        users: UserSource,
        /// Whether that is everybody if it is whoever set it off.
        is_for_all: bool,
    },
    /// They get points in the game they play.
    Reward {
        /// How many, and how often.
        reward: Reward,
        /// The people.
        users: UserSource,
        /// Whether its form says that one can choose them.
        says_who: bool,
    },
    /// A team gets points of its own in every game.
    RewardTeam {
        /// How many, and how often.
        reward: Reward,
        /// The team.
        side: Side,
    },
    /// Clocks do something.
    OrderClock {
        /// The clocks.
        picks: Picks,
        /// What.
        order: ClockOrder,
    },
    /// There is another time on clocks that count up.
    ShiftClock {
        /// The clocks.
        picks: Picks,
        /// Whether it is that time or that much later or earlier.
        shift: ClockShift,
        /// The time.
        by: Reading,
    },
    /// People get points on the boards for the best scores, all of them together as one team.
    RaiseHighScores {
        /// How many.
        points: i32,
        /// The people.
        users: UserSource,
    },
    /// Those boards are wiped.
    WipeHighScores,
}

impl Play {
    pub(super) fn fresh(kind: PlayKind) -> Self {
        let (picks, users) = (Picks::default(), UserSource::Trigger);
        match kind {
            PlayKind::Enlist => Self::Enlist(Enlisting::default()),
            PlayKind::Discharge { is_for_all } => Self::Discharge { users, is_for_all },
            PlayKind::Reward { says_who } => Self::Reward {
                reward: Reward::default(),
                users,
                says_who,
            },
            PlayKind::RewardTeam => Self::RewardTeam {
                reward: Reward::default(),
                side: Side::RED,
            },
            PlayKind::OrderClock => Self::OrderClock {
                picks,
                order: ClockOrder::default(),
            },
            PlayKind::ShiftClock => Self::ShiftClock {
                picks,
                shift: ClockShift::default(),
                by: Reading::default(),
            },
            PlayKind::RaiseHighScores => Self::RaiseHighScores { points: 0, users },
            PlayKind::WipeHighScores => Self::WipeHighScores,
        }
    }

    /// The same with no more given than there may be.
    pub(super) fn within(self, limits: GiftLimits) -> Self {
        match self {
            Self::RaiseHighScores { points, users } => Self::RaiseHighScores {
                points: points.clamp(0, limits.amount),
                users,
            },
            other => other,
        }
    }

    pub(super) const fn kind(&self) -> PlayKind {
        match self {
            Self::Enlist(_) => PlayKind::Enlist,
            Self::Discharge { is_for_all, .. } => PlayKind::Discharge {
                is_for_all: *is_for_all,
            },
            Self::Reward { says_who, .. } => PlayKind::Reward {
                says_who: *says_who,
            },
            Self::RewardTeam { .. } => PlayKind::RewardTeam,
            Self::OrderClock { .. } => PlayKind::OrderClock,
            Self::ShiftClock { .. } => PlayKind::ShiftClock,
            Self::RaiseHighScores { .. } => PlayKind::RaiseHighScores,
            Self::WipeHighScores => PlayKind::WipeHighScores,
        }
    }

    /// The furniture it is about.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::OrderClock { picks, .. } | Self::ShiftClock { picks, .. } => Some(picks),
            _ => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::OrderClock { picks, .. } | Self::ShiftClock { picks, .. } => Some(picks),
            _ => None,
        }
    }

    /// Whether it is about whoever set the trigger off, and does nothing if nobody did.
    pub(super) const fn needs_somebody(&self) -> bool {
        matches!(
            self,
            Self::Enlist(Enlisting {
                users: UserSource::Trigger,
                ..
            }) | Self::Discharge {
                users: UserSource::Trigger,
                ..
            } | Self::Reward {
                users: UserSource::Trigger,
                ..
            } | Self::RaiseHighScores {
                users: UserSource::Trigger,
                ..
            }
        )
    }
}

/// What a condition asks about the games of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameCheckKind {
    /// Whether people are in a team.
    Plays {
        /// Whether its form says that one can choose who, and whether it is about all of them. That of the one with
        /// another name does not, though one can.
        says_who: bool,
    },
    /// Whether a team has so many points.
    Score,
    /// Whether it has some place.
    Place,
    /// Whether a round of Battle Banzai goes on.
    BanzaiRuns,
    /// What time it is on clocks.
    Clocks,
    /// What people have scored on boards for the best scores.
    HighScore,
}

/// What a condition asks about the games of a room, and of whom.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameCheck {
    /// People are in a team.
    Plays {
        /// Which, or any if it is none.
        side: Side,
        /// The people.
        users: UserSource,
        /// Whether all of them have to be.
        quantifier: Quantifier,
        /// Whether its form says that one can choose either.
        says_who: bool,
    },
    /// A team does so well.
    Contest(Contest),
    /// A round of Battle Banzai goes on.
    BanzaiRuns,
    /// It is some time on clocks.
    Clocks(ClockCheck),
    /// People have scored so much on boards for the best scores.
    HighScore(HighScoreCheck),
}

impl GameCheck {
    pub(super) fn fresh(kind: GameCheckKind) -> Self {
        match kind {
            GameCheckKind::Plays { says_who } => Self::Plays {
                side: Side::RED,
                users: UserSource::Trigger,
                quantifier: Quantifier::All,
                says_who,
            },
            GameCheckKind::Score => Self::Contest(Contest::fresh(false)),
            GameCheckKind::Place => Self::Contest(Contest::fresh(true)),
            GameCheckKind::BanzaiRuns => Self::BanzaiRuns,
            GameCheckKind::Clocks => Self::Clocks(ClockCheck::default()),
            GameCheckKind::HighScore => Self::HighScore(HighScoreCheck::default()),
        }
    }

    pub(super) const fn kind(&self) -> GameCheckKind {
        match self {
            Self::Plays { says_who, .. } => GameCheckKind::Plays {
                says_who: *says_who,
            },
            Self::Contest(contest) => match contest.is {
                Standing::Score { .. } => GameCheckKind::Score,
                Standing::Place(_) => GameCheckKind::Place,
            },
            Self::BanzaiRuns => GameCheckKind::BanzaiRuns,
            Self::Clocks(_) => GameCheckKind::Clocks,
            Self::HighScore(_) => GameCheckKind::HighScore,
        }
    }

    /// The furniture it is about.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match self {
            Self::Clocks(check) => Some(&check.picks),
            _ => None,
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match self {
            Self::Clocks(check) => Some(&mut check.picks),
            _ => None,
        }
    }
}

/// A question of what time it is on clocks that count up.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClockCheck {
    /// The clocks.
    pub picks: Picks,
    /// How the time on them is to compare.
    pub comparison: Comparison,
    /// With what.
    pub with: Reading,
    /// Whether all of them have to.
    pub quantifier: Quantifier,
}

/// A question of what people have scored on boards for the best scores, however long ago.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighScoreCheck {
    /// The boards. One stays picked though it leaves the room, and nobody has scored anything on it then. If none were
    /// picked, nobody has scored what is asked for, nor anything else.
    pub boards: Vec<ItemId>,
    /// How the best of what somebody has scored is to compare.
    pub order: Order,
    /// With what.
    pub points: i32,
    /// The people.
    pub users: UserSource,
    /// Whether all of them have to.
    pub quantifier: Quantifier,
}

impl Default for HighScoreCheck {
    fn default() -> Self {
        Self {
            boards: Vec::new(),
            order: Order::AtLeast,
            points: 0,
            users: UserSource::default(),
            quantifier: Quantifier::default(),
        }
    }
}
