//! How much wired may do in a room, and from when on that is too much.

/// How much wired may do in a room, and from when on that is too much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorRules {
    /// How many thousandths of a second are counted together.
    pub window: u32,
    /// How much work there may be in those.
    pub work: u32,
    /// How many lots of effects may wait at once.
    pub waiting: u32,
    /// How many thousandths of a second a stack may take, on the whole, before that is too long.
    pub average: u32,
    /// How many a single one may take.
    pub peak: u32,
    /// For how many windows in a row stacks have to take too long for it to be said.
    pub slow_windows: u32,
    /// How many hundredths of the work there may be are a lot of it.
    pub busy_percent: u32,
    /// For how many windows in a row it has to be a lot for the room to count as a heavy one.
    pub busy_windows: u32,
    /// How many hundredths of all that can wait are a lot of it.
    pub waiting_percent: u32,
    /// How deep one thing may be in the middle of another that it comes of.
    pub depth: u32,
    /// How many things of one sort may set wired off in a while.
    pub events: u32,
    /// How many thousandths of a second that while is.
    pub events_window: u32,
    /// For how many thousandths of a second wired is stopped where there are more. If it is none it goes on, but for what
    /// is too much.
    pub stops_for: u32,
}

impl Default for MonitorRules {
    fn default() -> Self {
        Self {
            window: 1_000,
            work: 10_000,
            waiting: 1_000,
            average: 50,
            peak: 150,
            slow_windows: 2,
            busy_percent: 70,
            busy_windows: 5,
            waiting_percent: 60,
            depth: 10,
            events: 1_000,
            events_window: 1_000,
            stops_for: 0,
        }
    }
}

impl MonitorRules {
    /// The shortest window there can be, in thousandths of a second.
    const SHORTEST: u32 = 250;

    /// The same, as far as it makes sense.
    #[must_use]
    pub fn settled(self) -> Self {
        let average = self.average.max(1);
        Self {
            window: self.window.max(Self::SHORTEST),
            work: self.work.max(1),
            waiting: self.waiting.max(1),
            average,
            peak: self.peak.max(average),
            slow_windows: self.slow_windows.max(1),
            busy_percent: self.busy_percent.clamp(1, 100),
            busy_windows: self.busy_windows.max(1),
            waiting_percent: self.waiting_percent.clamp(1, 100),
            ..self
        }
    }
}
