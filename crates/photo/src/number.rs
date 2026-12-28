//! Numbers of one kind made into another, the way the emulator's language does it.

/// A number without what is behind the point. One that is too large is the largest there is.
#[expect(
    clippy::cast_possible_truncation,
    reason = "cutting it off is what is asked for"
)]
pub(crate) fn whole(number: f64) -> i64 {
    number as i64
}

/// A whole number as one that can have something behind the point.
#[expect(
    clippy::cast_precision_loss,
    reason = "none here is larger than fits exactly"
)]
pub(crate) fn real(number: i64) -> f64 {
    number as f64
}

/// The nearest number of half the size.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the emulator counts with these"
)]
pub(crate) fn single(number: f64) -> f32 {
    number as f32
}

/// The nearest whole number, with an exact half made larger.
pub(crate) fn rounded(number: f64) -> i64 {
    whole((number + 0.5).floor())
}

/// The nearest number that a colour can have.
pub(crate) fn byte(number: f32) -> u8 {
    u8::try_from(rounded(f64::from(number)).clamp(0, 255)).unwrap_or(u8::MAX)
}

/// How many something is, for a list. Less than nothing is nothing.
pub(crate) fn count(number: i64) -> usize {
    usize::try_from(number.max(0)).unwrap_or(usize::MAX)
}
