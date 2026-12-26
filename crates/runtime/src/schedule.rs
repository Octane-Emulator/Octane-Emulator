//! When the next cycle is due, and what to do about cycles that came due while the shard was busy.

use std::time::{Duration, Instant};

/// What a shard does when it falls behind its schedule.
///
/// # Why this is a choice and not a detail
///
/// The reference implementation uses Java's `scheduleAtFixedRate`, which does not drop a missed
/// cycle: once a worker falls behind, the cycles it owes run one after another with no delay
/// between them. A room cycle moves each walking unit one tile, so a backlog of ten cycles makes
/// every unit in that room cross ten tiles at once — a visible jump, and for a roller or a wired
/// trigger a visible misfire.
///
/// Dropping the backlog instead costs the opposite: the room runs slow for a moment and everything
/// in it happens later than it should, but nothing happens *wrongly*.
///
/// Neither answer is free, so the policy is configurable and [`CatchUp::default`] is the
/// conservative one. Setting [`CatchUp::All`] reproduces the reference implementation exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatchUp {
    /// Run every owed cycle back to back, as `scheduleAtFixedRate` does.
    All,
    /// Run at most this many owed cycles and drop the rest.
    ///
    /// `AtMost(0)` drops the whole backlog and resumes on the next deadline.
    AtMost(u32),
}

impl Default for CatchUp {
    /// [`AtMost`](CatchUp::AtMost)`(0)`: a late room is better than a room whose units teleport.
    fn default() -> Self {
        Self::AtMost(0)
    }
}

/// What a shard should do now that a deadline has come due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Advance {
    /// How many cycles to run now. Always at least one.
    pub cycles: u32,
    /// How many owed cycles were dropped.
    pub skipped: u32,
    /// When the next cycle is due.
    pub next: Instant,
}

/// Works out what to do when the cycle due at `due` is reached at `now`.
///
/// The next deadline stays on the original grid — `due + period × n` — so a shard that runs late
/// does not drift further late with every cycle, which is the property `scheduleAtFixedRate` has
/// and `scheduleWithFixedDelay` does not.
///
/// Called only once a deadline is due; `now` before `due` is treated as exactly on time.
#[must_use]
pub fn advance(due: Instant, period: Duration, now: Instant, catch_up: CatchUp) -> Advance {
    if period.is_zero() {
        // A zero period has no grid to stay on; treated as "run once, come straight back".
        return Advance {
            cycles: 1,
            skipped: 0,
            next: now,
        };
    }

    let late = now.saturating_duration_since(due);
    // Integer division on nanoseconds: exact, and the whole point is to discard the remainder,
    // which is the part of the period that has not elapsed yet.
    #[allow(
        clippy::integer_division,
        reason = "the remainder is deliberately discarded"
    )]
    let owed = u32::try_from(late.as_nanos() / period.as_nanos()).unwrap_or(u32::MAX);

    let allowed = match catch_up {
        CatchUp::All => owed,
        CatchUp::AtMost(limit) => owed.min(limit),
    };

    Advance {
        cycles: allowed.saturating_add(1),
        skipped: owed - allowed,
        // Realign to the grid: the deadline after every cycle that has come due, run or dropped.
        next: next_deadline(due, period, owed),
    }
}

/// `due + period × (owed + 1)`, clamped rather than overflowing.
fn next_deadline(due: Instant, period: Duration, owed: u32) -> Instant {
    let steps = owed.saturating_add(1);
    period
        .checked_mul(steps)
        .and_then(|ahead| due.checked_add(ahead))
        .unwrap_or_else(|| due.checked_add(period).unwrap_or(due))
}
