//! Falling asleep, and being shown out for it.
//!
//! Somebody who does nothing for long enough is shown asleep to the room, and after longer still is
//! sent out of it, so that a room is not kept busy by people who have left their computer. Time here
//! is counted in cycles, which is how the hotel's settings give it.

/// How many cycles a room runs in a second. The room settings give seconds.
const CYCLES_PER_SECOND: u32 = 2;

/// How long somebody may do nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdleRules {
    /// After more cycles than this they are asleep.
    pub sleep_after: u32,
    /// After this many cycles they are sent out. The room's owner never is.
    pub leave_after: u32,
}

impl Default for IdleRules {
    /// What the reference implementation's database ships: two and a half minutes, and seven and a
    /// half. Its code falls back to 240 and 480 cycles for a hotel whose database has neither.
    fn default() -> Self {
        Self {
            sleep_after: 300,
            leave_after: 900,
        }
    }
}

/// What a room's owner chose about idling, in seconds. `None` leaves it to the hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IdleChoice {
    /// How long until somebody falls asleep.
    pub sleep_after_seconds: Option<u32>,
    /// How long until they are sent out.
    pub leave_after_seconds: Option<u32>,
}

impl IdleRules {
    /// The rules for a room: the hotel's, as far as the owner did not choose otherwise.
    ///
    /// Without a choice about leaving, people are sent out as long after falling asleep as they are
    /// elsewhere in the hotel, and never sooner than elsewhere. Otherwise a room where people take
    /// long to fall asleep would send them out before they did.
    #[must_use]
    pub fn with_choice(self, choice: IdleChoice) -> Self {
        let cycles = |seconds: u32| seconds.saturating_mul(CYCLES_PER_SECOND);

        let sleep_after = choice.sleep_after_seconds.map_or(self.sleep_after, cycles);
        let asleep_for = self.leave_after.saturating_sub(self.sleep_after);
        let leave_after = choice.leave_after_seconds.map_or_else(
            || self.leave_after.max(sleep_after.saturating_add(asleep_for)),
            cycles,
        );
        Self {
            sleep_after,
            leave_after,
        }
    }
}

/// How long somebody has done nothing.
///
/// Being asleep is a thing that happens once and is told once. The reference implementation keeps a
/// flag for it and also works it out from the hotel's number of cycles, so that in a room with a
/// longer time of its own somebody counts as asleep before anybody is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Idleness {
    cycles: u32,
    asleep: bool,
}

impl Idleness {
    /// Lets some cycles go by, and says whether they fell asleep in them. Somebody who is `busy` does
    /// not, though they are doing nothing.
    pub(super) const fn pass(&mut self, cycles: u32, rules: IdleRules, busy: bool) -> bool {
        self.cycles = self.cycles.saturating_add(cycles);
        let falls_asleep = !self.asleep && !busy && self.cycles > rules.sleep_after;
        if falls_asleep {
            self.asleep = true;
        }
        falls_asleep
    }

    /// Whether it has been long enough to send them out.
    pub(super) const fn has_outstayed(self, rules: IdleRules) -> bool {
        self.cycles >= rules.leave_after
    }

    /// They fall asleep now, however little time has gone by.
    pub(super) const fn doze(&mut self) {
        self.asleep = true;
    }

    pub(super) const fn is_asleep(self) -> bool {
        self.asleep
    }

    /// They did something. Says whether that woke them.
    pub(super) const fn stir(&mut self) -> bool {
        let woke = self.asleep;
        self.cycles = 0;
        self.asleep = false;
        woke
    }
}

#[cfg(test)]
mod tests {
    use super::{IdleChoice, IdleRules, Idleness};

    const RULES: IdleRules = IdleRules {
        sleep_after: 3,
        leave_after: 5,
    };

    #[test]
    fn they_fall_asleep_once_and_leave_later() {
        let mut idleness = Idleness::default();
        let slept: Vec<bool> = (0..6).map(|_| idleness.pass(1, RULES, false)).collect();

        assert_eq!(slept, [false, false, false, true, false, false]);
        assert!(idleness.is_asleep());
        assert!(idleness.has_outstayed(RULES));
    }

    #[test]
    fn they_are_sent_out_in_the_very_cycle_the_time_is_up() {
        let mut idleness = Idleness::default();
        idleness.pass(4, RULES, false);
        assert!(!idleness.has_outstayed(RULES));
        idleness.pass(1, RULES, false);
        assert!(idleness.has_outstayed(RULES));
    }

    /// A shard that fell behind reports how many cycles it dropped. They went by all the same.
    #[test]
    fn dropped_cycles_count() {
        let mut idleness = Idleness::default();
        assert!(idleness.pass(100, RULES, false));
        assert!(!idleness.pass(100, RULES, false));
    }

    #[test]
    fn stirring_starts_the_count_again() {
        let mut idleness = Idleness::default();
        idleness.pass(3, RULES, false);
        assert!(!idleness.stir(), "they were still awake");
        assert!(!idleness.pass(3, RULES, false));
        assert!(idleness.pass(1, RULES, false));
        assert!(idleness.stir());
        assert!(!idleness.is_asleep());
    }

    /// The reference implementation asks only in the one cycle the time is up, so that somebody who
    /// is dancing then does not fall asleep afterwards either.
    #[test]
    fn somebody_who_is_busy_falls_asleep_when_they_are_no_longer() {
        let mut idleness = Idleness::default();
        assert!(!idleness.pass(4, RULES, true));
        assert!(idleness.pass(1, RULES, false));
    }

    #[test]
    fn falling_asleep_early_does_not_bring_the_leaving_nearer() {
        let mut idleness = Idleness::default();
        idleness.doze();
        assert!(idleness.is_asleep());
        assert!(!idleness.pass(4, RULES, false), "they were asleep already");
        assert!(!idleness.has_outstayed(RULES));
    }

    #[test]
    fn a_room_without_a_choice_has_the_hotels_rules() {
        let hotel = IdleRules::default();
        assert_eq!(hotel.with_choice(IdleChoice::default()), hotel);
    }

    #[test]
    fn a_room_may_choose_both() {
        let choice = IdleChoice {
            sleep_after_seconds: Some(10),
            leave_after_seconds: Some(20),
        };
        assert_eq!(
            IdleRules::default().with_choice(choice),
            IdleRules {
                sleep_after: 20,
                leave_after: 40
            }
        );
    }

    #[test]
    fn choosing_only_the_sleep_moves_the_leaving_later_but_never_sooner() {
        let leave_after = |seconds| {
            let choice = IdleChoice {
                sleep_after_seconds: Some(seconds),
                leave_after_seconds: None,
            };
            IdleRules::default().with_choice(choice).leave_after
        };
        assert_eq!(leave_after(600), 1200 + 600);
        assert_eq!(leave_after(10), 900);
    }
}
