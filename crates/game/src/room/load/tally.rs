//! What becomes of a room that a program has filled, for whoever asks.
//!
//! The room counts, and the hotel reads. It is numbers alone, so neither ever waits for the other.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

/// How far it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The room is being opened and filled.
    Starting,
    /// It is full.
    Active,
    /// It is to be emptied.
    Stopping,
    /// It is as it was.
    Completed,
    /// It could not be filled.
    Failed,
}

impl Phase {
    const fn number(self) -> u8 {
        match self {
            Self::Starting => 0,
            Self::Active => 1,
            Self::Stopping => 2,
            Self::Completed => 3,
            Self::Failed => 4,
        }
    }

    const fn of(number: u8) -> Self {
        match number {
            0 => Self::Starting,
            1 => Self::Active,
            2 => Self::Stopping,
            3 => Self::Completed,
            _ => Self::Failed,
        }
    }

    /// Whether there is more to come.
    #[must_use]
    pub const fn is_running(self) -> bool {
        matches!(self, Self::Starting | Self::Active | Self::Stopping)
    }
}

/// How a room does that is filled.
#[derive(Debug, Clone, PartialEq)]
pub struct Figures {
    /// How far it is.
    pub phase: Phase,
    /// How many bots there are.
    pub bots: u32,
    /// How much furniture that does nothing.
    pub items: u32,
    /// How many rollers.
    pub rollers: u32,
    /// How many triggers of wired.
    pub stacks: u32,
    /// How much the bots have said.
    pub lines: u64,
    /// How often wired was set off.
    pub events: u64,
    /// How often one of its effects did something.
    pub effects: u64,
    /// For how many thousandths of a second it goes on, or went on if it is over.
    pub lasts: u64,
    /// How many thousandths of a second the last cycle of the room took.
    pub cycle: f64,
    /// Why it could not be filled, or nothing.
    pub error: String,
}

/// What the room counts.
#[derive(Debug)]
pub struct Tally {
    phase: AtomicU8,
    is_stopped: AtomicBool,
    pub(super) bots: AtomicU32,
    pub(super) items: AtomicU32,
    pub(super) rollers: AtomicU32,
    pub(super) stacks: AtomicU32,
    pub(super) lines: AtomicU64,
    pub(super) events: AtomicU64,
    pub(super) effects: AtomicU64,
    cycle: AtomicU64,
    began: Instant,
    lasted: OnceLock<u64>,
    error: OnceLock<String>,
}

/// Nothing is settled by one of these numbers for another.
pub(super) const LOOSELY: Ordering = Ordering::Relaxed;

impl Default for Tally {
    fn default() -> Self {
        Self {
            phase: AtomicU8::new(Phase::Starting.number()),
            is_stopped: AtomicBool::new(false),
            bots: AtomicU32::new(0),
            items: AtomicU32::new(0),
            rollers: AtomicU32::new(0),
            stacks: AtomicU32::new(0),
            lines: AtomicU64::new(0),
            events: AtomicU64::new(0),
            effects: AtomicU64::new(0),
            cycle: AtomicU64::new(0),
            began: Instant::now(),
            lasted: OnceLock::new(),
            error: OnceLock::new(),
        }
    }
}

impl Tally {
    /// How far it is.
    #[must_use]
    pub fn phase(&self) -> Phase {
        Phase::of(self.phase.load(Ordering::Acquire))
    }

    /// All of it.
    #[must_use]
    pub fn figures(&self) -> Figures {
        Figures {
            phase: self.phase(),
            bots: self.bots.load(LOOSELY),
            items: self.items.load(LOOSELY),
            rollers: self.rollers.load(LOOSELY),
            stacks: self.stacks.load(LOOSELY),
            lines: self.lines.load(LOOSELY),
            events: self.events.load(LOOSELY),
            effects: self.effects.load(LOOSELY),
            lasts: self.lasted.get().copied().unwrap_or_else(|| self.age()),
            cycle: f64::from_bits(self.cycle.load(LOOSELY)),
            error: self.error.get().cloned().unwrap_or_default(),
        }
    }

    fn age(&self) -> u64 {
        u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// It is to end. A room that is not full yet stays empty.
    pub fn ask_to_stop(&self) {
        self.is_stopped.store(true, Ordering::Release);
        self.pass(Phase::Active, Phase::Stopping);
    }

    pub(super) fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Acquire)
    }

    /// The room is full. If it was to end before that, it is about to be emptied.
    pub(super) fn begin(&self) {
        self.pass(Phase::Starting, Phase::Active);
        if self.is_stopped() {
            self.pass(Phase::Active, Phase::Stopping);
        }
    }

    fn pass(&self, from: Phase, to: Phase) {
        let (from, to) = (from.number(), to.number());
        // If it is further than that, it stays there.
        let _ = self
            .phase
            .compare_exchange(from, to, Ordering::AcqRel, Ordering::Acquire);
    }

    /// It cannot be filled, because of this.
    pub fn fail(&self, why: &str) {
        if self.phase().is_running() {
            // Whatever was wrong first is what is told.
            let _ = self.error.set(why.to_owned());
            self.end(Phase::Failed);
        }
    }

    /// It is over. That it has failed stays as it is.
    pub(super) fn finish(&self) {
        if self.phase().is_running() {
            self.end(Phase::Completed);
        }
    }

    fn end(&self, phase: Phase) {
        let _ = self.lasted.set(self.age());
        self.phase.store(phase.number(), Ordering::Release);
    }

    pub(super) fn note_cycle(&self, millis: f64) {
        self.cycle.store(millis.to_bits(), LOOSELY);
    }
}
