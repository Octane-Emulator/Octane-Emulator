//! Noticing when somebody says too much.

use std::time::{Duration, Instant};

use octane_game::Rights;

/// How soon after a line the next may follow, in a hotel that asks for a pause.
const PAUSE: Duration = Duration::from_millis(750);

/// How long after somebody was reported for a word they are not again, for the staff know of it.
const REPORT_EVERY: Duration = Duration::from_secs(60);

/// How many lines there may be at once where a hotel gives them out.
const BUDGET: i64 = 2;
/// How often it gives out another, in milliseconds.
const BUDGET_EVERY: i64 = 600;

/// What counts as saying too much, and what comes of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloodRules {
    /// Whether every line has to wait for three quarters of a second after the one before it.
    pub asks_for_a_pause: bool,
    /// What comes of saying too much.
    pub on_flood: OnFlood,
    /// Whether it counts for those with rights in the room, too.
    pub counts_with_rights: bool,
}

/// What comes of saying too much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnFlood {
    /// They are muted, for longer each time: this many seconds twice over, then five times, then ten.
    Mute(i32),
    /// What is too much is not said.
    Drop,
}

/// What becomes of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// It may be said.
    Said,
    /// It is too much.
    Dropped,
    /// It is too much, and whoever says it is to be muted for this many seconds.
    Muted(i32),
}

/// How much somebody has been saying.
#[derive(Debug, Clone, Default)]
pub struct Pace {
    last_line: Option<Instant>,
    lines: Lines,
    budget: Budget,
    /// How often they have said too much since they came in.
    floods: i32,
    /// When they were last reported for a word.
    reported: Option<Instant>,
}

impl Pace {
    /// Whether they have waited long enough since their last line. One that comes too soon does not
    /// count as one.
    pub fn has_paused(&mut self, rules: &FloodRules, now: Instant) -> bool {
        let is_too_soon = self
            .last_line
            .is_some_and(|last| now.saturating_duration_since(last) < PAUSE);
        if rules.asks_for_a_pause && is_too_soon {
            return false;
        }
        self.last_line = Some(now);
        true
    }

    /// Whether the staff is to hear of a word they have used, which counts as having heard of it.
    pub fn is_to_be_reported(&mut self, now: Instant) -> bool {
        let is_recent = self
            .reported
            .is_some_and(|last| now.saturating_duration_since(last) < REPORT_EVERY);
        if !is_recent {
            self.reported = Some(now);
        }
        !is_recent
    }

    /// Whether they may hold up a habbicon in a room, which takes from what they may say if a hotel counts that. `millis`
    /// is the time of day.
    pub fn may_hold_up(&mut self, rules: &FloodRules, has_rights: bool, millis: i64) -> bool {
        let is_exempt = has_rights && !rules.counts_with_rights;
        rules.on_flood != OnFlood::Drop || is_exempt || self.budget.take(millis)
    }

    /// Counts a line said in a room with this much protection, by somebody with these rights in it.
    /// `millis` is the time of day.
    pub fn count(
        &mut self,
        rules: &FloodRules,
        protection: i32,
        rights: Rights,
        now: Instant,
        millis: i64,
    ) -> Verdict {
        let is_exempt = rights != Rights::None && !rules.counts_with_rights;
        match rules.on_flood {
            OnFlood::Drop if is_exempt || self.budget.take(millis) => Verdict::Said,
            OnFlood::Drop => Verdict::Dropped,
            OnFlood::Mute(seconds) => {
                let lines = self.lines.count(now);
                let is_flood = patience(protection).is_some_and(|patience| lines > patience);
                if is_exempt || !is_flood {
                    return Verdict::Said;
                }
                self.lines = Lines::default();
                self.floods = self.floods.saturating_add(1);
                let times = self.floods.saturating_mul(self.floods).saturating_add(1);
                Verdict::Muted(seconds.saturating_mul(times))
            }
        }
    }
}

/// How many lines a room takes in a row, by how strictly it is protected. The numbers are the
/// client's.
const fn patience(protection: i32) -> Option<u32> {
    match protection {
        0 => Some(3),
        1 => Some(4),
        2 => Some(5),
        _ => None,
    }
}

/// Lines said of late, of which one is forgotten every second.
///
/// The reference implementation forgets them by the room's clock, so the first is gone after
/// anything up to a second. Here it is after a whole one, whenever it was said.
#[derive(Debug, Clone, Copy, Default)]
struct Lines {
    count: u32,
    since: Option<Instant>,
}

impl Lines {
    fn count(&mut self, now: Instant) -> u32 {
        let since = self.since.unwrap_or(now);
        let passed = now.saturating_duration_since(since).as_secs();
        self.count = self
            .count
            .saturating_sub(u32::try_from(passed).unwrap_or(u32::MAX));
        self.since = if self.count == 0 {
            Some(now)
        } else {
            since.checked_add(Duration::from_secs(passed))
        };
        self.count += 1;
        self.count
    }
}

/// Lines somebody may still say, of which one comes back at every stroke of a clock.
#[derive(Debug, Clone, Copy)]
struct Budget {
    lines: i64,
    stroke: Option<i64>,
}

impl Default for Budget {
    fn default() -> Self {
        Self {
            lines: BUDGET,
            stroke: None,
        }
    }
}

impl Budget {
    fn take(&mut self, millis: i64) -> bool {
        let stroke = millis.div_euclid(BUDGET_EVERY);
        let passed = self.stroke.map_or(0, |last| stroke.saturating_sub(last));
        self.lines = self.lines.saturating_add(passed.max(0)).min(BUDGET);
        self.stroke = Some(stroke);
        if self.lines == 0 {
            return false;
        }
        self.lines -= 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use octane_game::Rights;

    use super::{FloodRules, OnFlood, Pace, Verdict};

    const RULES: FloodRules = FloodRules {
        asks_for_a_pause: false,
        on_flood: OnFlood::Mute(30),
        counts_with_rights: false,
    };

    /// Lines this many milliseconds apart: what becomes of each.
    fn say(rules: FloodRules, protection: i32, rights: Rights, apart: &[u64]) -> Vec<Verdict> {
        let mut pace = Pace::default();
        let mut now = Instant::now();
        let mut millis = 0;
        apart
            .iter()
            .map(|&apart| {
                now += Duration::from_millis(apart);
                millis += i64::try_from(apart).unwrap_or_default();
                pace.count(&rules, protection, rights, now, millis)
            })
            .collect()
    }

    #[test]
    fn a_room_takes_more_the_less_it_is_protected() {
        for (protection, patience) in [(0, 3), (1, 4), (2, 5)] {
            let mut expected = vec![Verdict::Said; patience];
            expected.push(Verdict::Muted(60));
            let lines = vec![0; patience + 1];
            assert_eq!(say(RULES, protection, Rights::None, &lines), expected);
        }
        assert_eq!(
            say(RULES, 3, Rights::None, &[0; 50]),
            vec![Verdict::Said; 50]
        );
    }

    #[test]
    fn a_line_is_forgotten_every_second() {
        let slowly = [1000; 20];
        assert_eq!(
            say(RULES, 0, Rights::None, &slowly),
            vec![Verdict::Said; 20]
        );
        let after_a_rest = [0, 0, 0, 999, 1];
        let verdicts = say(RULES, 0, Rights::None, &after_a_rest);
        assert_eq!(verdicts.get(3), Some(&Verdict::Muted(60)));
        let after_a_second = [0, 0, 0, 1000, 0];
        let verdicts = say(RULES, 0, Rights::None, &after_a_second);
        assert_eq!(verdicts.get(3), Some(&Verdict::Said));
        assert_eq!(verdicts.get(4), Some(&Verdict::Muted(60)));
    }

    #[test]
    fn every_flood_is_muted_for_longer() {
        let mutes: Vec<Verdict> = say(RULES, 0, Rights::None, &[0; 12])
            .into_iter()
            .filter(|&verdict| verdict != Verdict::Said)
            .collect();
        assert_eq!(
            mutes,
            [Verdict::Muted(60), Verdict::Muted(150), Verdict::Muted(300)]
        );
    }

    #[test]
    fn rights_are_an_excuse_unless_the_hotel_says_otherwise() {
        let said = vec![Verdict::Said; 9];
        assert_eq!(say(RULES, 0, Rights::Given, &[0; 9]), said);
        let dropping = FloodRules {
            on_flood: OnFlood::Drop,
            ..RULES
        };
        assert_eq!(say(dropping, 0, Rights::Given, &[0; 9]), said);

        let strict = FloodRules {
            counts_with_rights: true,
            ..RULES
        };
        assert!(say(strict, 0, Rights::Owner, &[0; 9]).contains(&Verdict::Muted(60)));
    }

    #[test]
    fn a_habbicon_is_a_line_only_where_lines_are_counted_out() {
        let dropping = FloodRules {
            on_flood: OnFlood::Drop,
            ..RULES
        };
        let now = Instant::now();
        let mut pace = Pace::default();
        let mut shows = |millis| pace.may_hold_up(&dropping, false, millis);
        assert_eq!([600, 700, 1199].map(&mut shows), [true, true, false]);
        assert_eq!([1200, 1201].map(&mut shows), [true, false], "one is back");
        // What they say and what they show comes out of the same.
        let said = pace.count(&dropping, 0, Rights::None, now, 1202);
        assert_eq!(said, Verdict::Dropped);
        let said = pace.count(&dropping, 0, Rights::None, now, 1800);
        assert_eq!(said, Verdict::Said);
        assert!(!pace.may_hold_up(&dropping, false, 1801));

        assert!(pace.may_hold_up(&dropping, true, 1801));
        let strict = FloodRules {
            counts_with_rights: true,
            ..dropping
        };
        assert!(!pace.may_hold_up(&strict, true, 1801));
        assert!(pace.may_hold_up(&RULES, false, 1801));
    }

    #[test]
    fn a_pause_is_only_asked_for_where_the_hotel_does() {
        let now = Instant::now();
        let later = |millis| now + Duration::from_millis(millis);
        let mut pace = Pace::default();
        assert!(pace.has_paused(&RULES, now) && pace.has_paused(&RULES, now));

        let asking = FloodRules {
            asks_for_a_pause: true,
            ..RULES
        };
        assert!(!pace.has_paused(&asking, later(749)));
        assert!(
            pace.has_paused(&asking, later(750)),
            "counted from the last"
        );
        assert!(!pace.has_paused(&asking, later(751)));
    }
}
