//! What somebody has in their pocket, as far as a room says anything about it.

use std::sync::atomic::{AtomicI32, Ordering};

/// How much somebody has of what bots can tell them they have. The hotel counts it, whichever room they are in.
#[derive(Debug, Default)]
pub struct Pocket {
    credits: AtomicI32,
    duckets: AtomicI32,
    points: AtomicI32,
}

impl Pocket {
    /// They have so many credits now.
    pub fn count_credits(&self, credits: i32) {
        self.credits.store(credits, Ordering::Relaxed);
    }

    /// They have so many duckets now.
    pub fn count_duckets(&self, duckets: i32) {
        self.duckets.store(duckets, Ordering::Relaxed);
    }

    /// They have so much now of what the hotel gives people first of all.
    pub fn count_points(&self, points: i32) {
        self.points.store(points, Ordering::Relaxed);
    }

    /// How many credits they have.
    #[must_use]
    pub fn credits(&self) -> i32 {
        self.credits.load(Ordering::Relaxed)
    }

    /// How many duckets.
    #[must_use]
    pub fn duckets(&self) -> i32 {
        self.duckets.load(Ordering::Relaxed)
    }

    /// How much of what the hotel gives people first of all.
    #[must_use]
    pub fn points(&self) -> i32 {
        self.points.load(Ordering::Relaxed)
    }
}
