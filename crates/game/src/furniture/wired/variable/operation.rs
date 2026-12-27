//! What can be done with a number, and how two can be compared.

/// The places a digit can have in a number, counted in twos.
const PLACES: std::ops::Range<i32> = 0..32;

/// What is done with a number to make another of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Operation {
    /// The other number takes its place.
    #[default]
    Set,
    /// The other is added.
    Add,
    /// The other is taken away.
    Subtract,
    /// It is so many times what it was.
    Multiply,
    /// It is parted in so many, and what is left over is dropped.
    Divide,
    /// It is so many times itself.
    Power,
    /// What is left over when it is parted in so many.
    Remainder,
    /// It is no less than the other.
    AtLeast,
    /// It is no more than the other.
    AtMost,
    /// It is any number from zero to just below the other.
    Random,
    /// It is as far from zero as it was, and above it.
    Absolute,
    /// The digits both have.
    And,
    /// The digits either has.
    Or,
    /// The digits only one has.
    Xor,
    /// The digits it has not.
    Not,
    /// The digits go up some places.
    Up,
    /// The digits go down some places.
    Down,
    /// How many digits it has.
    CountDigits,
    /// The place of a digit, from some place on.
    Find(Hunt),
    /// Whether it has the digit in some place.
    ReadDigit,
    /// It has that digit from now on.
    PutDigit,
    /// It has not.
    DropDigit,
    /// It has if it had not, and the other way round.
    TurnDigit,
}

/// How a digit is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hunt {
    /// Whether one is wanted that is there, or one that is not.
    pub is_there: bool,
    /// Whether it is looked for downwards.
    pub is_down: bool,
    /// Whether the place it sets out from does not count.
    pub is_beyond: bool,
}

impl Operation {
    /// The numbers from which on digits are looked for: up or down from a place, and beyond it.
    const HUNTS: i32 = 111;
    const HUNTS_BEYOND: i32 = 119;

    /// The one with a number. Any there is none for is [`Set`](Self::Set).
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            1 => Self::Add,
            2 => Self::Subtract,
            3 => Self::Multiply,
            4 => Self::Divide,
            5 => Self::Power,
            6 => Self::Remainder,
            40 => Self::AtLeast,
            41 => Self::AtMost,
            50 => Self::Random,
            60 => Self::Absolute,
            100 => Self::And,
            101 => Self::Or,
            102 => Self::Xor,
            103 => Self::Not,
            104 => Self::Up,
            105 => Self::Down,
            110 => Self::CountDigits,
            111..=114 => Self::Find(Hunt::of(number - Self::HUNTS, false)),
            115 => Self::ReadDigit,
            116 => Self::PutDigit,
            117 => Self::DropDigit,
            118 => Self::TurnDigit,
            119..=122 => Self::Find(Hunt::of(number - Self::HUNTS_BEYOND, true)),
            _ => Self::Set,
        }
    }

    /// Its number, in the client and in the database.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Set => 0,
            Self::Add => 1,
            Self::Subtract => 2,
            Self::Multiply => 3,
            Self::Divide => 4,
            Self::Power => 5,
            Self::Remainder => 6,
            Self::AtLeast => 40,
            Self::AtMost => 41,
            Self::Random => 50,
            Self::Absolute => 60,
            Self::And => 100,
            Self::Or => 101,
            Self::Xor => 102,
            Self::Not => 103,
            Self::Up => 104,
            Self::Down => 105,
            Self::CountDigits => 110,
            Self::Find(hunt) => {
                let first = if hunt.is_beyond {
                    Self::HUNTS_BEYOND
                } else {
                    Self::HUNTS
                };
                first + hunt.number()
            }
            Self::ReadDigit => 115,
            Self::PutDigit => 116,
            Self::DropDigit => 117,
            Self::TurnDigit => 118,
        }
    }

    /// Whether it needs no other number.
    #[must_use]
    pub const fn is_alone(self) -> bool {
        matches!(self, Self::Absolute | Self::Not | Self::CountDigits)
    }

    /// What becomes of a number with another. `chance` has a number from zero to just below one it is given.
    ///
    /// What does not fit is as near to it as can be.
    #[must_use]
    pub fn apply(self, value: i32, other: i32, chance: impl FnOnce(u32) -> i32) -> i32 {
        match self {
            Self::Set => other,
            Self::Add => value.saturating_add(other),
            Self::Subtract => value.saturating_sub(other),
            Self::Multiply => value.saturating_mul(other),
            Self::Divide => match (other, value) {
                (0, 0) => 0,
                (0, 1..) => i32::MAX,
                (0, _) => i32::MIN,
                // Only the least number there is does not fit, and it stays what it is.
                _ => value.wrapping_div(other),
            },
            Self::Power => power(value, other),
            Self::Remainder if other == 0 => 0,
            Self::Remainder => value.wrapping_rem(other),
            Self::AtLeast => value.max(other),
            Self::AtMost => value.min(other),
            Self::Random => match u32::try_from(other) {
                Ok(bound @ 1..) => chance(bound),
                _ => 0,
            },
            Self::Absolute => value.saturating_abs(),
            Self::And => value & other,
            Self::Or => value | other,
            Self::Xor => value ^ other,
            Self::Not => !value,
            Self::Up => value.wrapping_shl(places(other)),
            Self::Down => (value.cast_unsigned() >> places(other)).cast_signed(),
            Self::CountDigits => i32::try_from(value.count_ones()).unwrap_or_default(),
            Self::Find(hunt) => hunt.find(value, other),
            Self::ReadDigit => (digit(other) & value != 0).into(),
            Self::PutDigit => value | digit(other),
            Self::DropDigit => value & !digit(other),
            Self::TurnDigit => value ^ digit(other),
        }
    }
}

impl Hunt {
    /// Four in a row, beginning with one that is not there, upwards.
    const fn of(number: i32, is_beyond: bool) -> Self {
        Self {
            is_there: number & 1 == 1,
            is_down: number & 2 == 2,
            is_beyond,
        }
    }

    const fn number(self) -> i32 {
        self.is_there as i32 + 2 * (self.is_down as i32)
    }

    /// The place of the first digit that is wanted, or -1 if there is none.
    fn find(self, value: i32, from: i32) -> i32 {
        let step = if self.is_down { -1 } else { 1 };
        let mut place = if self.is_beyond {
            from.wrapping_add(step)
        } else {
            from
        };
        while PLACES.contains(&place) {
            if (value & digit(place) != 0) == self.is_there {
                return place;
            }
            place += step;
        }
        -1
    }
}

/// The number with one digit in some place, or none at all if there is no such place.
fn digit(place: i32) -> i32 {
    if PLACES.contains(&place) {
        1 << place
    } else {
        0
    }
}

/// So many places, as far as there are any.
fn places(number: i32) -> u32 {
    number.clamp(0, 31).unsigned_abs()
}

/// A number so many times itself. Below zero there is no such thing, and it is nothing.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a number that is too big for it is as near to it as can be, which is what is wanted"
)]
fn power(value: i32, times: i32) -> i32 {
    if times < 0 {
        return 0;
    }
    f64::from(value).powf(f64::from(times)).round() as i32
}

/// How a number is to compare with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Order {
    /// It is greater.
    Above,
    /// It is greater or the same.
    AtLeast,
    /// It is the same.
    #[default]
    Same,
    /// It is less or the same.
    AtMost,
    /// It is less.
    Below,
    /// It is any other.
    Other,
}

impl Order {
    /// The one with a number as it is stored. Any there is none for is [`Same`](Self::Same).
    #[must_use]
    pub const fn of(number: i32) -> Self {
        match number {
            0 => Self::Above,
            1 => Self::AtLeast,
            3 => Self::AtMost,
            4 => Self::Below,
            5 => Self::Other,
            _ => Self::Same,
        }
    }

    /// The one the client knows by a number.
    #[must_use]
    pub const fn sent(number: i32) -> Self {
        match number {
            0 => Self::Below,
            2 => Self::Above,
            3 => Self::AtMost,
            4 => Self::Other,
            5 => Self::AtLeast,
            _ => Self::Same,
        }
    }

    /// The number it is stored by.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Above => 0,
            Self::AtLeast => 1,
            Self::Same => 2,
            Self::AtMost => 3,
            Self::Below => 4,
            Self::Other => 5,
        }
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn on_the_wire(self) -> i32 {
        match self {
            Self::Below => 0,
            Self::Same => 1,
            Self::Above => 2,
            Self::AtMost => 3,
            Self::Other => 4,
            Self::AtLeast => 5,
        }
    }

    /// Whether a number compares with another like that.
    #[must_use]
    pub const fn holds(self, number: i32, other: i32) -> bool {
        match self {
            Self::Above => number > other,
            Self::AtLeast => number >= other,
            Self::Same => number == other,
            Self::AtMost => number <= other,
            Self::Below => number < other,
            Self::Other => number != other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(number: i32, value: i32, other: i32) -> i32 {
        Operation::of(number).apply(value, other, |bound| bound.cast_signed() - 1)
    }

    #[test]
    fn every_operation_has_its_number() {
        for number in 0..=130 {
            let operation = Operation::of(number);
            assert!(operation == Operation::Set || operation.number() == number);
        }
    }

    #[test]
    fn what_does_not_fit_is_as_near_as_can_be() {
        assert_eq!(apply(1, i32::MAX, 1), i32::MAX);
        assert_eq!(apply(3, i32::MIN, 2), i32::MIN);
        assert_eq!(apply(5, -10, 11), i32::MIN);
        assert_eq!(apply(5, 10, 10), i32::MAX);
        assert_eq!(apply(4, i32::MIN, -1), i32::MIN);
        assert_eq!(apply(60, i32::MIN, 0), i32::MAX);
    }

    #[test]
    fn dividing_by_nothing_goes_as_far_as_it_can() {
        assert_eq!(apply(4, 7, 0), i32::MAX);
        assert_eq!(apply(4, -7, 0), i32::MIN);
        assert_eq!(apply(4, 0, 0), 0);
        assert_eq!(apply(6, 7, 0), 0);
    }

    #[test]
    fn a_digit_is_looked_for_from_a_place_on() {
        // 0b1010 has digits in the places 1 and 3.
        assert_eq!(apply(111, 0b1010, 1), 2);
        assert_eq!(apply(112, 0b1010, 1), 1);
        assert_eq!(apply(113, 0b1010, 1), 0);
        assert_eq!(apply(114, 0b1010, 2), 1);
        assert_eq!(apply(120, 0b1010, 1), 3);
        assert_eq!(apply(120, 0b1010, 3), -1);
        assert_eq!(apply(112, 0b1010, 40), -1);
    }

    #[test]
    fn digits_that_come_down_leave_none_behind() {
        assert_eq!(apply(105, -1, 28), 0b1111);
        assert_eq!(apply(104, 1, 99), i32::MIN);
    }
}
