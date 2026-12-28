//! Which way furniture goes, by the numbers the client's forms have for it.

use crate::floor::Direction;
use crate::furniture::Facings;

/// Which way a piece is moved, as the client's form has it.
///
/// It is one of the ways there are, or a choice of some of them that chance makes. A number the form does
/// not have is kept as it is, and moves nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Heading(pub i32);

impl Heading {
    /// The ways the piece may go, any of which will do. There are none if it stays where it is.
    ///
    /// The form's arrows are those of a room seen from the side: what it calls north is one row down.
    #[must_use]
    pub const fn ways(self) -> &'static [Direction] {
        use Direction::{East, North, NorthEast, NorthWest, South, SouthEast, SouthWest, West};
        match self.0 {
            1 => &[South, East, North, West],
            2 => &[East, West],
            3 => &[South, North],
            4 => &[North],
            5 => &[East],
            6 => &[South],
            7 => &[West],
            8 => &[SouthEast],
            9 => &[NorthEast],
            10 => &[NorthWest],
            11 => &[SouthWest],
            _ => &[],
        }
    }
}

/// How a piece is turned, as the client's form has it. A number the form does not have turns nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Turn(pub i32);

impl Turn {
    /// The ways a piece may face after it that faces some way now, any of which will do. Where it is known
    /// which ways it can face it is one of those.
    #[must_use]
    pub fn from(self, facing: Direction, facings: Option<Facings>) -> Vec<Direction> {
        if let Some(facings) = facings {
            return match self.0 {
                1 => vec![facings.turned(facing, true)],
                2 => vec![facings.turned(facing, false)],
                3 if facings.iter().any(|way| way != facing) => {
                    facings.iter().filter(|&way| way != facing).collect()
                }
                _ => vec![facing],
            };
        }
        let quarter = |by: i32| Direction::from_rotation(i32::from(facing.rotation()) + by);
        match self.0 {
            1 => vec![quarter(2)],
            2 => vec![quarter(-2)],
            3 => {
                let straight = [0, 2, 4, 6].map(Direction::from_rotation).into_iter();
                straight.filter(|&way| way != facing).collect()
            }
            _ => vec![facing],
        }
    }
}

/// What a piece does that cannot go on the way it goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Detour {
    /// It waits until it can.
    #[default]
    Wait,
    /// It turns an eighth to the right.
    Right,
    /// It turns a quarter to the right.
    FarRight,
    /// It turns an eighth to the left.
    Left,
    /// It turns a quarter to the left.
    FarLeft,
    /// It turns back.
    Back,
    /// It turns any way there is.
    Anywhere,
}

impl Detour {
    /// The one the client knows by a number, if there is one.
    #[must_use]
    pub const fn of(number: i32) -> Option<Self> {
        Some(match number {
            0 => Self::Wait,
            1 => Self::Right,
            2 => Self::FarRight,
            3 => Self::Left,
            4 => Self::FarLeft,
            5 => Self::Back,
            6 => Self::Anywhere,
            _ => return None,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Wait => 0,
            Self::Right => 1,
            Self::FarRight => 2,
            Self::Left => 3,
            Self::FarLeft => 4,
            Self::Back => 5,
            Self::Anywhere => 6,
        }
    }

    /// The way it goes on after it went some way, or nothing if chance is to say.
    #[must_use]
    pub const fn after(self, way: Direction) -> Option<Direction> {
        let by = match self {
            Self::Wait => 0,
            Self::Right => 1,
            Self::FarRight => 2,
            Self::Left => -1,
            Self::FarLeft => -2,
            Self::Back => 4,
            Self::Anywhere => return None,
        };
        Some(Direction::from_rotation(way.rotation() as i32 + by))
    }
}

#[cfg(test)]
mod tests {
    use super::{Detour, Heading, Turn};
    use crate::floor::Direction;

    #[test]
    fn what_the_form_does_not_have_moves_and_turns_nothing() {
        for number in [0, -1, 12, i32::MAX] {
            assert!(Heading(number).ways().is_empty(), "{number}");
        }
        for number in [0, -1, 4] {
            assert_eq!(Turn(number).from(Direction::West, None), [Direction::West]);
        }
    }

    #[test]
    fn a_piece_turned_by_chance_comes_to_face_another_way() {
        let ways = Turn(3).from(Direction::East, None);
        let others = [Direction::North, Direction::South, Direction::West];
        assert_eq!(ways, others);
        assert_eq!(Turn(3).from(Direction::NorthEast, None).len(), 4);
    }

    #[test]
    fn a_detour_goes_by_the_number_it_has() {
        for number in 0..7 {
            assert_eq!(Detour::of(number).map(Detour::number), Some(number));
        }
        assert_eq!(Detour::of(7), None);
        let after_north = |detour: Detour| detour.after(Direction::North);
        assert_eq!(after_north(Detour::FarLeft), Some(Direction::West));
        assert_eq!(after_north(Detour::Back), Some(Direction::South));
        assert_eq!(after_north(Detour::Anywhere), None);
    }
}
