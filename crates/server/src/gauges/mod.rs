//! How the hotel is doing: who is in, what its rooms take, what goes over its connections, and whether anything is
//! wrong. The client shows it to those who may see it.

mod machine;
pub mod page;
pub mod report;

use std::sync::mpsc::Receiver;
use std::time::Duration;

use polaris_runtime::Pulse;

use crate::store::Errands;

pub(crate) use machine::memory;
pub(crate) use page::share as percent;

/// Reading how the hotel is doing.
pub(crate) const WATCHES: &str = "acc_emustats";
/// Finding people who would rather not be found.
pub(crate) const FINDS_ANYBODY: &str = "acc_can_stalk";

/// Up to how long each group of waits takes that are counted together, in microseconds. What takes longer is in the last.
const STEPS: [u64; 13] = [
    100, 250, 500, 1_000, 2_500, 5_000, 10_000, 25_000, 50_000, 100_000, 250_000, 500_000,
    1_000_000,
];

/// How long packets wait until the hotel gets to them.
#[derive(Debug, Clone, Default)]
pub struct Waits {
    count: u32,
    total: Duration,
    longest: Duration,
    steps: [u32; STEPS.len()],
}

impl Waits {
    /// One has waited this long.
    pub fn note(&mut self, wait: Duration) {
        self.count = self.count.saturating_add(1);
        self.total = self.total.saturating_add(wait);
        self.longest = self.longest.max(wait);
        let steps = self.steps.iter_mut().zip(STEPS);
        let step = steps
            .filter(|(_, most)| wait <= Duration::from_micros(*most))
            .map(|(step, _)| step)
            .next();
        if let Some(step) = step {
            *step = step.saturating_add(1);
        }
    }

    /// How many there were.
    #[must_use]
    pub const fn count(&self) -> u32 {
        self.count
    }

    /// How long one waited on average, in milliseconds.
    #[must_use]
    pub fn average(&self) -> f64 {
        if self.count == 0 {
            return 0.0;
        }
        millis(self.total) / f64::from(self.count)
    }

    /// Within how long 95 in 100 were seen to, in milliseconds, as near as the groups tell.
    #[must_use]
    pub fn most(&self) -> f64 {
        let wanted = (f64::from(self.count) * 0.95).ceil().max(1.0);
        let mut so_far = 0.0;
        for (step, most) in self.steps.iter().zip(STEPS) {
            so_far += f64::from(*step);
            if so_far >= wanted {
                return millis(Duration::from_micros(most));
            }
        }
        self.longest()
    }

    /// How long the longest was, in milliseconds.
    #[must_use]
    pub fn longest(&self) -> f64 {
        millis(self.longest)
    }
}

/// Somebody who is in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Present {
    /// Who.
    pub user: i32,
    /// What they are called.
    pub name: String,
    /// What their rank is called.
    pub rank: String,
    /// Which room they are in, or 0.
    pub room: i32,
    /// Whether they do not want it known that they are in.
    pub hides: bool,
    /// Whether they do not want to be followed.
    pub is_private: bool,
}

/// A room that is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Busy {
    /// Which.
    pub room: i32,
    /// What it is called.
    pub name: String,
    /// How many people are in it.
    pub players: i32,
}

/// What the hotel tells about itself.
#[derive(Debug)]
pub struct Figures {
    /// For how long it has been open.
    pub open_for: Duration,
    /// How many clients are connected.
    pub clients: usize,
    /// Who is in.
    pub people: Vec<Present>,
    /// The rooms that are open.
    pub rooms: Vec<Busy>,
    /// What the rooms say themselves, once they get to it.
    pub pulses: Receiver<Vec<Pulse>>,
    /// How many threads the rooms are divided over.
    pub workers: usize,
    /// How long packets have waited since this was last asked.
    pub waits: Waits,
    /// What has been asked of the database.
    pub errands: Errands,
    /// How many things it does by itself from time to time.
    pub routines: usize,
}

/// This long, in milliseconds.
fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}
