//! Time as a room counts it: in cycles.

/// How many cycles a room runs in a second.
const CYCLES_PER_SECOND: u32 = 2;

/// So many seconds in cycles.
pub(super) const fn seconds(seconds: u32) -> u32 {
    seconds.saturating_mul(CYCLES_PER_SECOND)
}

/// A time that runs out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Countdown(u32);

impl Countdown {
    /// A time of so many cycles.
    pub(super) const fn of(cycles: u32) -> Self {
        Self(cycles)
    }

    /// Lets some cycles go by, and says whether the time is up. It stays up.
    pub(super) const fn pass(&mut self, cycles: u32) -> bool {
        self.0 = self.0.saturating_sub(cycles);
        self.0 == 0
    }
}
