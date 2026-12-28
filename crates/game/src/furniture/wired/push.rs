//! What people are made to do: which way they are pushed and turned, whether they walk on, and how they are
//! held where they are.

use crate::floor::Direction;

/// How far somebody can be pushed at once, in squares.
const FURTHEST: i32 = 10;

/// Which way somebody is pushed, and how they are turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Push {
    /// The way they go, if they are to go anywhere.
    pub way: Option<Direction>,
    /// How they are turned, if they are.
    pub spin: Option<Spin>,
}

/// How somebody is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spin {
    /// They come to face some way.
    To(Direction),
    /// An eighth to the right.
    Right,
    /// An eighth to the left.
    Left,
}

impl Push {
    /// What stands for no way and for no turn.
    const NONE: i32 = -1;

    /// The push the client's form has with two numbers. Those it does not have stand for nothing.
    #[must_use]
    pub const fn sent(way: i32, spin: i32) -> Self {
        Self {
            way: Self::way_of(way),
            spin: match spin {
                9 => Some(Spin::Right),
                10 => Some(Spin::Left),
                _ => Spin::to(spin),
            },
        }
    }

    /// The same as it is stored, where the turns have other numbers.
    #[must_use]
    pub const fn stored(way: i32, spin: i32) -> Self {
        Self {
            way: Self::way_of(way),
            spin: match spin {
                8 => Some(Spin::Right),
                9 => Some(Spin::Left),
                _ => Spin::to(spin),
            },
        }
    }

    /// The number of the way they go, on the form as in the database.
    #[must_use]
    pub fn way(self) -> i32 {
        self.way.map_or(Self::NONE, |way| {
            mirrored(way.rotation().into()).rotation().into()
        })
    }

    /// The number the form has for how they are turned.
    #[must_use]
    pub fn spin_on_the_form(self) -> i32 {
        match self.spin {
            Some(Spin::Right) => 9,
            Some(Spin::Left) => 10,
            _ => self.straight_spin(),
        }
    }

    /// The number the database has for it.
    #[must_use]
    pub fn stored_spin(self) -> i32 {
        match self.spin {
            Some(Spin::Right) => 8,
            Some(Spin::Left) => 9,
            _ => self.straight_spin(),
        }
    }

    fn straight_spin(self) -> i32 {
        match self.spin {
            Some(Spin::To(way)) => way.rotation().into(),
            _ => Self::NONE,
        }
    }

    const fn way_of(number: i32) -> Option<Direction> {
        match number {
            0..8 => Some(mirrored(number)),
            _ => None,
        }
    }

    /// The number of squares nearest to this that somebody can be pushed at once.
    #[must_use]
    pub fn squares(number: i32) -> u8 {
        u8::try_from(number.clamp(1, FURTHEST)).unwrap_or(1)
    }
}

/// The way a number stands for on the form, or the number of a way. The form's arrows are those of a room seen
/// from the side: what it calls north is one row down.
const fn mirrored(number: i32) -> Direction {
    Direction::from_rotation(4 - number)
}

impl Spin {
    const fn to(number: i32) -> Option<Self> {
        match number {
            0..8 => Some(Self::To(Direction::from_rotation(number))),
            _ => None,
        }
    }

    /// The way somebody faces after it who faced some way.
    #[must_use]
    pub fn from(self, facing: Direction) -> Direction {
        let eighths = |by: i32| Direction::from_rotation(i32::from(facing.rotation()) + by);
        match self {
            Self::To(way) => way,
            Self::Right => eighths(1),
            Self::Left => eighths(-1),
        }
    }
}

/// Whether somebody who is put on furniture goes on to where they were walking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Resume {
    /// If they have come nearer to it.
    #[default]
    IfNearer,
    /// Always.
    Always,
    /// They stay there.
    Never,
}

impl Resume {
    /// The one the client knows by a number, if there is one.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::IfNearer,
            1 => Self::Always,
            2 => Self::Never,
            _ => return None,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::IfNearer => 0,
            Self::Always => 1,
            Self::Never => 2,
        }
    }
}

/// How somebody is held where they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Freeze {
    /// The effect they have on them meanwhile.
    pub glow: u16,
    /// Whether they are let go when they are taken somewhere else.
    pub ends_elsewhere: bool,
}

impl Freeze {
    /// The effects there are to choose from, in the order the form has them.
    const GLOWS: [u16; 5] = [218, 12, 11, 53, 163];

    /// The effect that stands at some place on the form.
    #[must_use]
    pub fn chosen(place: i32) -> Option<u16> {
        let place = usize::try_from(place).ok()?;
        Self::GLOWS.get(place).copied()
    }

    /// The place of the effect on the form.
    #[must_use]
    pub fn place(self) -> i32 {
        let place = Self::GLOWS.iter().position(|&glow| glow == self.glow);
        place
            .and_then(|place| i32::try_from(place).ok())
            .unwrap_or_default()
    }

    /// The same with an effect that is stored, unless it is none there is to choose from.
    #[must_use]
    pub fn with(self, glow: i32) -> Self {
        let glow = u16::try_from(glow).ok();
        let glow = glow.filter(|glow| Self::GLOWS.contains(glow));
        Self {
            glow: glow.unwrap_or(Self::default().glow),
            ..self
        }
    }
}

impl Default for Freeze {
    fn default() -> Self {
        Self {
            glow: 218,
            ends_elsewhere: false,
        }
    }
}

/// What people are told to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bidding {
    /// To sit down where they are.
    Sit,
    /// To lie down where they are.
    LieDown,
    /// To walk fast from now on.
    Hurry,
}

/// What a condition asks about somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Being {
    /// Whether they are frozen. There is a number on the form, which makes no difference.
    Frozen(u16),
    /// Whether they have this effect on them, or any at all if it is zero.
    Wearing(u16),
    /// Whether they have this in their hand, or anything at all if it is zero.
    Holding(u16),
    /// Whether they face one of some ways, with a bit for each, from north round to the right.
    Facing(u8),
}

impl Being {
    /// The nearest number an effect or something in a hand can have on a form.
    #[must_use]
    pub fn number(number: i32) -> u16 {
        u16::try_from(number.clamp(0, 10_000)).unwrap_or_default()
    }

    /// The ways a number has bits for.
    #[must_use]
    pub fn ways(number: i32) -> u8 {
        let [ways, ..] = number.to_le_bytes();
        ways
    }
}
