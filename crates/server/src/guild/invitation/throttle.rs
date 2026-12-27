//! How often people may be asked to join groups.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::time::{Duration, Instant};

/// How often somebody may be asked by anybody in [`REST_OF_ASKED`].
const PER_ASKED: usize = 5;
/// For how long an invitation counts against whoever was asked. They are not asked for the same group
/// twice in that time.
const REST_OF_ASKED: Duration = Duration::from_secs(30);
/// How often somebody may ask in [`REST_OF_INVITER`].
const PER_INVITER: usize = 20;
/// For how long an invitation counts against whoever has asked.
const REST_OF_INVITER: Duration = Duration::from_secs(60);
/// How many people and groups are kept before those are forgotten that do not matter any more.
const MOST_KEPT: usize = 10_000;

/// Who was asked of late, for what and by whom.
#[derive(Debug, Default)]
pub struct Throttle {
    asked: HashMap<i32, VecDeque<Instant>>,
    asked_for: HashMap<(i32, i32), Instant>,
    inviters: HashMap<i32, VecDeque<Instant>>,
}

impl Throttle {
    /// Whether somebody may ask somebody once more to join a group.
    pub fn allows(&mut self, inviter: i32, user: i32, guild: i32, now: Instant) -> bool {
        let last = self.asked_for.get(&(user, guild));
        last.is_none_or(|&at| now.saturating_duration_since(at) >= REST_OF_ASKED)
            && recent(&mut self.asked, &user, now, REST_OF_ASKED) < PER_ASKED
            && recent(&mut self.inviters, &inviter, now, REST_OF_INVITER) < PER_INVITER
    }

    /// Notes that somebody has asked somebody.
    pub fn note(&mut self, inviter: i32, user: i32, guild: i32, now: Instant) {
        if self.asked_for.len() > MOST_KEPT {
            self.asked_for
                .retain(|_, at| now.saturating_duration_since(*at) < REST_OF_ASKED);
            self.asked
                .retain(|_, times| count(times, now, REST_OF_ASKED) > 0);
            self.inviters
                .retain(|_, times| count(times, now, REST_OF_INVITER) > 0);
        }
        self.asked_for.insert((user, guild), now);
        self.asked.entry(user).or_default().push_back(now);
        self.inviters.entry(inviter).or_default().push_back(now);
    }
}

fn recent<Key: Eq + Hash>(
    all: &mut HashMap<Key, VecDeque<Instant>>,
    key: &Key,
    now: Instant,
    rest: Duration,
) -> usize {
    all.get_mut(key).map_or(0, |times| count(times, now, rest))
}

/// How many of these still count. The others are forgotten.
fn count(times: &mut VecDeque<Instant>, now: Instant, rest: Duration) -> usize {
    while times
        .front()
        .is_some_and(|&at| now.saturating_duration_since(at) >= rest)
    {
        times.pop_front();
    }
    times.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nobody_is_asked_too_often() {
        let mut throttle = Throttle::default();
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        for guild in 0..5 {
            assert!(throttle.allows(guild, 7, guild, at(0)));
            throttle.note(guild, 7, guild, at(0));
            assert!(!throttle.allows(9, 7, guild, at(0)));
        }
        assert!(!throttle.allows(9, 7, 6, at(29)));
        assert!(throttle.allows(9, 7, 1, at(30)));
        for user in 10..30 {
            assert!(throttle.allows(60, user, 1, at(40)));
            throttle.note(60, user, 1, at(40));
        }
        assert!(!throttle.allows(60, 50, 1, at(99)));
        assert!(throttle.allows(60, 50, 1, at(100)));
    }
}
