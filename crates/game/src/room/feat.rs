//! What people get further with by what they do.
//!
//! A room knows that somebody has scored or that a crab is fed, and not what a hotel makes of it. It says so by
//! [`Entry::Feat`](super::Entry::Feat), and the hotel knows how far they are and what they get for it.

use std::borrow::Cow;

/// How much further somebody gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// By so much.
    By(i32),
    /// Up to so much, if they are not that far.
    UpTo(i32),
}

/// Something somebody has done that is counted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feat {
    /// Who. They need not be in the room, or in the hotel at all.
    pub user: i32,
    /// What it counts for, by its name in the emulator.
    pub name: Cow<'static, str>,
    /// How much.
    pub step: Step,
}

impl Feat {
    /// Somebody has done this so many times.
    #[must_use]
    pub const fn new(user: i32, name: &'static str, times: i32) -> Self {
        Self {
            user,
            name: Cow::Borrowed(name),
            step: Step::By(times),
        }
    }
}
