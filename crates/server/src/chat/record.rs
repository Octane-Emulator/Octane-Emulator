use std::collections::HashSet;

/// How many people somebody may ignore, as in the official client.
const MOST_IGNORED: usize = 500;

/// What the hotel keeps of how somebody takes part in chat.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatRecord {
    /// Until when they are muted, in seconds since 1970.
    pub muted_until: i64,
    /// Whom they ignore, the longest ignored first.
    pub ignored: Vec<i32>,
    /// Whom they have blocked.
    pub blocked: HashSet<i32>,
    /// Words they do not want to read, in small letters.
    pub masked_words: Vec<String>,
    /// The bubbles they have bought.
    pub owned_bubbles: HashSet<i32>,
}

/// What came of ignoring somebody.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ignored {
    /// They were ignored already.
    Already,
    /// They are now.
    Newly,
    /// They are now, and this one is not any more: there were too many.
    InPlaceOf(i32),
}

impl ChatRecord {
    /// How many more seconds they are muted for.
    #[must_use]
    pub fn mute_left(&self, now: i64) -> i32 {
        let left = self.muted_until.saturating_sub(now).max(0);
        i32::try_from(left).unwrap_or(i32::MAX)
    }

    /// Mutes them for so many seconds more: a mute that is still running is made longer.
    pub fn mute(&mut self, seconds: i32, now: i64) {
        self.muted_until = self
            .muted_until
            .max(now)
            .saturating_add(i64::from(seconds.max(0)))
            // As far as the database holds.
            .min(i64::from(i32::MAX));
    }

    /// Lets them speak again.
    pub const fn unmute(&mut self) {
        self.muted_until = 0;
    }

    /// Ignores somebody.
    pub fn ignore(&mut self, user: i32) -> Ignored {
        if self.ignored.contains(&user) {
            return Ignored::Already;
        }
        let first = (self.ignored.len() >= MOST_IGNORED).then(|| self.ignored.remove(0));
        self.ignored.push(user);
        first.map_or(Ignored::Newly, Ignored::InPlaceOf)
    }

    /// Ignores somebody no longer. Says whether they were ignored.
    pub fn stop_ignoring(&mut self, user: i32) -> bool {
        let before = self.ignored.len();
        self.ignored.retain(|&ignored| ignored != user);
        self.ignored.len() < before
    }
}

#[cfg(test)]
mod tests {
    use super::{ChatRecord, Ignored, MOST_IGNORED};

    #[test]
    fn a_mute_is_added_to_the_one_that_is_running() {
        let mut record = ChatRecord::default();
        record.mute(30, 100);
        assert_eq!(record.mute_left(110), 20);
        record.mute(30, 110);
        assert_eq!(record.mute_left(110), 50);
        assert_eq!(record.mute_left(160), 0);
        assert_eq!(record.mute_left(1000), 0);
        record.mute(30, 1000);
        assert_eq!(record.mute_left(1000), 30, "not from when the last ended");
    }

    #[test]
    fn a_mute_never_ends_later_than_can_be_written_down() {
        let mut record = ChatRecord::default();
        record.mute(i32::MAX, 1_800_000_000);
        assert_eq!(record.muted_until, i64::from(i32::MAX));
        record.mute(-5, 1_800_000_000);
        assert_eq!(record.muted_until, i64::from(i32::MAX));
    }

    #[test]
    fn whoever_was_ignored_first_makes_room_for_one_too_many() {
        let mut record = ChatRecord::default();
        let most = i32::try_from(MOST_IGNORED).unwrap_or_default();
        for user in 1..=most {
            assert_eq!(record.ignore(user), Ignored::Newly);
        }
        assert_eq!(record.ignore(1), Ignored::Already);
        assert_eq!(record.ignore(9999), Ignored::InPlaceOf(1));
        assert_eq!(record.ignored.len(), MOST_IGNORED);
        assert!(record.stop_ignoring(9999));
        assert!(!record.stop_ignoring(9999));
    }
}
