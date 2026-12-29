//! Time as wired counts it: in pulses, of which there are ten to a cycle.
//!
//! A room runs twice a second, and wired is set to the twentieth of one. What falls due during a cycle is
//! seen to at its beginning, pulse by pulse, so everything happens in the order it should. People do not
//! keep to cycles. What comes of something they do between two of them has waited for as long as it was to
//! when its turn comes, and for less than half a second more.

/// How many pulses there are in a cycle.
pub(super) const PULSES: u64 = 10;

/// How many moments there are in a cycle: each pulse, and the time after each.
pub(super) const MOMENTS: u64 = 2 * PULSES;

/// How many thousandths of a second a pulse is.
pub(in crate::room) const PULSE: u32 = 50;

/// So many thousandths of a second in pulses: one at least.
pub(super) fn pulses(thousandths: u32) -> u64 {
    u64::from(thousandths.div_euclid(PULSE).max(1))
}

/// The pulse some time falls in, in thousandths of a second.
pub(super) fn pulse_at(time: u64) -> u64 {
    time.div_euclid(PULSE.into())
}

/// How many thousandths of a second so many pulses take.
pub(super) fn thousandths(pulses: u64) -> u64 {
    pulses.saturating_mul(PULSE.into())
}

/// The clocks of a room.
#[derive(Debug, Clone)]
pub(super) struct Clock {
    /// The pulse it is.
    now: u64,
    /// The pulse the clocks were started at.
    start: u64,
    /// The pulse they are to be started again at.
    restart: Option<u64>,
    /// How many occasions there have been: commands, pulses and rounds of steps.
    occasion: u64,
    /// Whether it is some time after the last pulse of a cycle, and before the first of the next.
    is_between: bool,
    /// Whether all pulses of the cycle have been seen to ahead of time, and the room does what else belongs to it. It has
    /// only just begun for that.
    is_ahead: bool,
    /// How many pulses have been left out since the last, if a cycle that comes late has begun.
    left_out: u64,
}

impl Clock {
    /// The clocks of a room that has just opened.
    pub(super) const fn new() -> Self {
        Self {
            now: PULSES - 1,
            start: 0,
            restart: None,
            occasion: 0,
            is_between: true,
            is_ahead: false,
            left_out: 0,
        }
    }

    pub(super) const fn now(&self) -> u64 {
        self.now
    }

    pub(super) const fn start(&self) -> u64 {
        self.start
    }

    /// The moment it is, which comes later for what people do than for the last pulse before that.
    pub(super) const fn moment(&self) -> u64 {
        2 * self.now + self.is_between as u64
    }

    /// The time it is, in thousandths of a second. What somebody does between two cycles counts for it as done when
    /// the next begins.
    pub(super) fn time(&self) -> u64 {
        thousandths(if self.is_between {
            self.next_cycle()
        } else {
            self.now
        })
    }

    /// The time it is for whatever flies, in thousandths of a second. It is the same but for what happens once the pulses of a
    /// cycle have been seen to, which belongs to the beginning of that.
    pub(super) fn time_of_flight(&self) -> u64 {
        if self.is_ahead && !self.is_between {
            thousandths(self.cycle_began())
        } else {
            self.time()
        }
    }

    /// The first pulse by which so many have gone by.
    pub(super) const fn after(&self, pulses: u64) -> u64 {
        if self.is_between {
            self.now + self.left_out + pulses + 1
        } else if self.is_ahead {
            self.cycle_began() + pulses
        } else {
            self.now + pulses
        }
    }

    /// The pulse it is as far as what clients see goes. What somebody does between two cycles counts as done when
    /// the first of them began.
    pub(super) const fn seen(&self) -> u64 {
        if self.is_between {
            self.cycle_began()
        } else {
            self.now
        }
    }

    /// The cycle it is.
    pub(super) const fn cycle(&self) -> u64 {
        self.now.div_euclid(PULSES)
    }

    /// The first pulse of this one.
    pub(super) const fn cycle_began(&self) -> u64 {
        self.cycle() * PULSES
    }

    /// The first pulse of the next cycle.
    pub(super) const fn next_cycle(&self) -> u64 {
        (self.cycle() + 1) * PULSES + self.left_out
    }

    /// The pulses of the cycle that comes so many after this one, which it is now.
    pub(super) fn advance(&mut self, cycles: u32) -> std::ops::Range<u64> {
        let first = (self.cycle() + u64::from(cycles)) * PULSES;
        self.now = first;
        if let Some(start) = self.restart.take_if(|restart| *restart <= first) {
            self.start = start;
        }
        first..first + PULSES
    }

    /// Comes to a pulse.
    pub(super) const fn come_to(&mut self, pulse: u64) {
        self.now = pulse;
        self.is_between = false;
        self.is_ahead = false;
        self.left_out = 0;
        self.begin();
    }

    /// The pulses of the cycle have been seen to, and the last of them is this.
    pub(super) const fn end_with(&mut self, pulse: u64) {
        self.come_to(pulse);
        self.is_ahead = true;
    }

    /// Somebody is about to do something, for which they have not waited for a cycle.
    pub(super) const fn interrupt(&mut self) {
        self.is_between = true;
        self.begin();
    }

    /// A cycle begins, and something is about to happen before the first pulse of it. So many cycles have been left out.
    pub(super) const fn begin_late(&mut self, cycles: u32) {
        self.interrupt();
        self.left_out = cycles as u64 * PULSES;
    }

    /// Something else is about to happen. All that comes of one thing counts as happening at once, and a box
    /// acts only once at a time.
    pub(super) const fn begin(&mut self) {
        self.occasion += 1;
    }

    /// Which occasion this is.
    pub(super) const fn occasion(&self) -> u64 {
        self.occasion
    }

    /// Has the clocks started again at the next cycle, and says when that is.
    pub(super) fn reset(&mut self) -> u64 {
        let next = self.next_cycle();
        *self.restart.get_or_insert(next)
    }

    /// How many cycles have gone by since the clocks were started. Until they are started again they go on.
    pub(super) const fn elapsed(&self) -> u64 {
        self.now.saturating_sub(self.start).div_euclid(PULSES)
    }
}

#[cfg(test)]
mod tests {
    use super::{Clock, pulse_at, pulses};

    #[test]
    fn a_time_falls_in_the_pulse_that_has_begun() {
        assert_eq!(pulse_at(99), 1);
        assert_eq!(pulse_at(100), 2);
    }

    #[test]
    fn a_reset_counts_from_the_next_cycle() {
        let mut clock = Clock::new();
        assert_eq!(clock.advance(3), 30..40);
        clock.come_to(34);
        assert_eq!(clock.elapsed(), 3);

        assert_eq!(clock.reset(), 40);
        assert_eq!(clock.elapsed(), 3, "they go on until then");
        clock.advance(1);
        assert_eq!((clock.start(), clock.elapsed()), (40, 0));
        clock.advance(2);
        assert_eq!(clock.elapsed(), 2);
    }

    #[test]
    fn no_time_is_shorter_than_a_pulse() {
        assert_eq!([0, 49, 50, 500, 5_000].map(pulses), [1, 1, 1, 10, 100]);
    }
}
