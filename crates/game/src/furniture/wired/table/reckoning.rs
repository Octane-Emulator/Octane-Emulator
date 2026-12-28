//! What can be done with the numbers in a table, which are longer than those of other variables.

use crate::furniture::wired::variable::{Hunt, Operation};

/// The places a digit can have in such a number, counted in twos.
const PLACES: std::ops::Range<i64> = 0..64;

impl Operation {
    /// What becomes of a number in a table with another. `chance` has a number from zero to just below one it is given.
    ///
    /// What does not fit goes on from the other end, but for powers, which are as near to it as can be.
    pub(super) fn apply_in_table(
        self,
        value: i64,
        other: i64,
        chance: impl FnOnce(u64) -> i64,
    ) -> i64 {
        let digit = digit(other);
        match self {
            Self::Set => other,
            Self::Add => value.wrapping_add(other),
            Self::Subtract => value.wrapping_sub(other),
            Self::Multiply => value.wrapping_mul(other),
            Self::Divide if other == 0 => match value {
                0 => 0,
                1.. => i64::MAX,
                _ => i64::MIN,
            },
            Self::Divide => value.wrapping_div(other),
            Self::Power => power(value, other),
            Self::Remainder if other == 0 => 0,
            Self::Remainder => value.wrapping_rem(other),
            Self::AtLeast => value.max(other),
            Self::AtMost => value.min(other),
            Self::Random => match u64::try_from(other) {
                Ok(bound @ 1..) => chance(bound),
                _ => 0,
            },
            Self::Absolute => value.wrapping_abs(),
            Self::And => value & other,
            Self::Or => value | other,
            Self::Xor => value ^ other,
            Self::Not => !value,
            Self::Up => value.wrapping_shl(places(other)),
            Self::Down => value.wrapping_shr(places(other)),
            Self::CountDigits => value.count_ones().into(),
            Self::Find(hunt) => found(hunt, value, other),
            Self::ReadDigit => (digit & value != 0).into(),
            Self::PutDigit => value | digit,
            Self::DropDigit => value & !digit,
            Self::TurnDigit => value ^ digit,
        }
    }
}

/// The number with one digit in some place, or none at all if there is no such place.
fn digit(place: i64) -> i64 {
    if PLACES.contains(&place) {
        1 << place
    } else {
        0
    }
}

/// By how many places a number goes up or down. After all there are it begins again.
fn places(number: i64) -> u32 {
    u32::try_from(number.rem_euclid(PLACES.end)).unwrap_or_default()
}

/// The place of the first digit that is wanted, or -1 if there is none.
fn found(hunt: Hunt, value: i64, from: i64) -> i64 {
    let step = if hunt.is_down { -1 } else { 1 };
    let mut place = match (hunt.is_beyond, PLACES.contains(&from)) {
        (true, false) => return -1,
        (true, true) => from + step,
        (false, _) => from,
    };
    while PLACES.contains(&place) {
        if (value & digit(place) != 0) == hunt.is_there {
            return place;
        }
        place += step;
    }
    -1
}

/// A number so many times itself.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    reason = "what does not fit is as near to it as can be, which is what is wanted"
)]
fn power(value: i64, times: i64) -> i64 {
    (value as f64).powf(times as f64) as i64
}

#[cfg(test)]
mod tests {
    use crate::furniture::wired::variable::Operation;

    fn apply(number: i32, value: i64, other: i64) -> i64 {
        Operation::of(number).apply_in_table(value, other, |bound| bound.cast_signed() - 1)
    }

    #[test]
    fn long_numbers_go_on_from_the_other_end() {
        assert_eq!(apply(1, i64::MAX, 1), i64::MIN);
        assert_eq!(apply(3, 3_000_000_000, 2), 6_000_000_000);
        assert_eq!(apply(4, i64::MIN, -1), i64::MIN);
        assert_eq!(apply(60, i64::MIN, 0), i64::MIN);
        assert_eq!(apply(5, 10, 30), i64::MAX);
        assert_eq!(apply(5, 2, -1), 0);
        assert_eq!(apply(50, 5, 7), 6);
        assert_eq!(apply(50, 5, -7), 0);
    }

    #[test]
    fn dividing_by_nothing_goes_as_far_as_it_can() {
        let divided = [7, -7, 0].map(|number| apply(4, number, 0));
        assert_eq!(divided, [i64::MAX, i64::MIN, 0]);
        assert_eq!(apply(6, 7, 0), 0);
    }

    #[test]
    fn digits_go_as_far_as_there_are_places() {
        assert_eq!(apply(104, 1, 40), 1 << 40);
        assert_eq!(apply(104, 1, 65), 2);
        assert_eq!(apply(105, -8, 1), -4);
        assert_eq!(apply(112, 1 << 50, 3), 50);
        assert_eq!(apply(120, 1 << 50, 50), -1);
        assert_eq!(apply(120, 1, -1), -1);
        assert_eq!(apply(113, 0b1010, 1), 0);
        assert_eq!(apply(116, 0, 63), i64::MIN);
        assert_eq!(apply(116, 5, 64), 5);
        assert_eq!(apply(110, -1, 0), 64);
    }
}
