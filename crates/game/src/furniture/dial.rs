//! What a clock shows, and what it is set to.

use super::Clock;

/// What a clock that counts up is said to be set to: the most it can show, in minutes and seconds.
const SHOWS_AT_MOST: i32 = 99 * 60 + 59;

/// The time on a clock and the time it is set to, in seconds.
///
/// Its state is both with a tab between them. Clients are shown the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dial {
    /// The time on it.
    pub now: i32,
    /// The time it is set to.
    pub set_to: i32,
}

impl Dial {
    /// Reads the state of a clock. What is missing or no number is zero.
    #[must_use]
    pub fn read(state: &str) -> Self {
        let mut parts = state.split('\t').map(|part| part.parse().unwrap_or(0));
        Self {
            now: parts.next().unwrap_or(0),
            set_to: parts.next().unwrap_or(0),
        }
    }

    /// How a clock begins that was left in this state: one that counts down is set back, and one that counts up is not.
    #[must_use]
    pub fn begun(clock: Clock, state: &str) -> Self {
        let was = Self::read(state);
        match clock {
            Clock::Down => Self {
                now: was.set_to,
                set_to: was.set_to,
            },
            Clock::Up => Self {
                now: was.now.max(0),
                set_to: SHOWS_AT_MOST,
            },
        }
    }

    /// The time a clock starts from.
    #[must_use]
    pub const fn start(self, clock: Clock) -> i32 {
        match clock {
            Clock::Down => self.set_to,
            Clock::Up => 0,
        }
    }

    /// The clock when somebody puts it down, with the shortest time it can be set to.
    #[must_use]
    pub fn put_down(self, clock: Clock, times: &[i32]) -> Self {
        let set_to = match clock {
            Clock::Down => self.set_to.max(times.first().copied().unwrap_or_default()),
            Clock::Up => SHOWS_AT_MOST,
        };
        let dial = Self { set_to, ..self };
        dial.reset(clock)
    }

    /// The clock when it is set to its next time. One that has run is first set back to the one it had.
    #[must_use]
    pub fn turned(self, clock: Clock, times: &[i32]) -> Self {
        let set_to = match clock {
            Clock::Up => SHOWS_AT_MOST,
            Clock::Down if self.now != self.set_to => self.set_to,
            Clock::Down => {
                let next = times.iter().find(|&&time| self.now < time);
                next.or(times.first()).copied().unwrap_or_default()
            }
        };
        Self { set_to, ..self }.reset(clock)
    }

    /// The clock with the time on it that it starts from.
    #[must_use]
    pub const fn reset(self, clock: Clock) -> Self {
        Self {
            now: self.start(clock),
            ..self
        }
    }

    /// The state this is.
    #[must_use]
    pub fn text(self) -> String {
        format!("{}\t{}", self.now, self.set_to)
    }

    /// Reads the times a clock can be set to, as the catalogue lists them. What is no number is zero.
    #[must_use]
    pub fn times(listed: &str) -> Vec<i32> {
        let times = listed.split(',');
        times.map(|time| time.parse().unwrap_or(0)).collect()
    }
}
