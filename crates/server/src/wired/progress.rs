//! How far wired may get people further with what the whole hotel counts.
//!
//! No room can say so by itself: a hotel lets wired do something with some of its achievements and reward tracks, and with
//! nothing else, and everybody gets only so much of each in a while, whichever rooms that comes from.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// What wired may do something with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    /// The names of all of it. There is nothing if the hotel does not let wired do anything.
    pub allowed: Arc<BTreeSet<String>>,
    /// How much of each somebody gets at most in such a while.
    pub most: i32,
    /// How long that is.
    pub window: Duration,
}

/// How many names a hotel can list, and how long each can be, in the client's units.
const MOST_NAMES: usize = 500;
const LONGEST_NAME: usize = 129;

/// How long that while is at most, in seconds: a week.
const LONGEST_WINDOW: i32 = 604_800;

/// What stands between a track and one of its tasks, if only that is on the list.
const BEFORE_TASK: char = ':';

impl Default for Policy {
    fn default() -> Self {
        Self::new(false, "", 0, 0)
    }
}

impl Policy {
    /// What a hotel has set: whether wired may do something at all, and with which of it, so much each in so many seconds.
    #[must_use]
    pub fn new(is_on: bool, allowed: &str, most: i32, seconds: i32) -> Self {
        let is_between = |character: char| {
            matches!(
                character,
                ',' | ';' | ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'
            )
        };
        let mut names = BTreeSet::new();
        for name in allowed.split(is_between) {
            if !is_on || most <= 0 || names.len() >= MOST_NAMES {
                break;
            }
            if !name.is_empty() && name.encode_utf16().count() <= LONGEST_NAME {
                names.insert(name.to_owned());
            }
        }
        let seconds = seconds.clamp(1, LONGEST_WINDOW).unsigned_abs();
        Self {
            allowed: Arc::new(names),
            most: most.max(0),
            window: Duration::from_secs(seconds.into()),
        }
    }

    /// Whether it may do something with this.
    #[must_use]
    pub fn allows(&self, name: &str) -> bool {
        self.allowed.contains(name)
    }

    /// Whether it may do something with a task of a track, be it with all of that or with this one.
    #[must_use]
    pub fn allows_task(&self, track: &str, task: &str) -> bool {
        self.allows(track) || self.allows(&format!("{track}{BEFORE_TASK}{task}"))
    }
}

/// Something that somebody only gets so much of.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Ration {
    /// An achievement.
    Achievement(String),
    /// A reward track, with all of its tasks.
    Track(String),
}

/// How much somebody has had of something in a while.
#[derive(Debug, Clone, Copy)]
struct Window {
    ends_at: Instant,
    had: i32,
}

/// How much everybody has had lately. It is forgotten when the hotel closes.
#[derive(Debug)]
pub struct Rations {
    windows: HashMap<(i32, Ration), Window>,
    /// How many can be kept. If there are more nobody new gets anything.
    most: usize,
}

impl Default for Rations {
    fn default() -> Self {
        Self::of(100_000)
    }
}

impl Rations {
    /// None yet, where there is room for so many.
    #[must_use]
    pub fn of(most: usize) -> Self {
        Self {
            windows: HashMap::new(),
            most,
        }
    }

    /// Gives somebody so much of something, or as much of it as they can still have. The while begins with the first they
    /// get.
    pub fn take(
        &mut self,
        user: i32,
        what: &Ration,
        wanted: i32,
        policy: &Policy,
        now: Instant,
    ) -> i32 {
        if user <= 0 || wanted <= 0 || policy.most <= 0 {
            return 0;
        }
        let key = (user, what.clone());
        let known = self.windows.get(&key);
        let is_new = known.is_none();
        if is_new && self.windows.len() >= self.most {
            self.windows.retain(|_, window| now < window.ends_at);
            if self.windows.len() >= self.most {
                return 0;
            }
        }
        let anew = Window {
            ends_at: now.checked_add(policy.window).unwrap_or(now),
            had: 0,
        };
        let window = self.windows.entry(key).or_insert(anew);
        if now >= window.ends_at {
            *window = anew;
        }
        let given = wanted.min(policy.most.saturating_sub(window.had)).max(0);
        window.had = window.had.saturating_add(given);
        given
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{Policy, Ration, Rations};

    #[test]
    fn wired_may_do_nothing_unless_the_hotel_says_so() {
        let is_allowed = |is_on, allowed, most| Policy::new(is_on, allowed, most, 60).allows("Tag");
        assert!(is_allowed(true, "Login, Tag;Dance", 1));
        assert!(!is_allowed(false, "Tag", 1));
        assert!(!is_allowed(true, "tag", 1));
        assert!(!is_allowed(true, "Tag", 0));
        assert!(!is_allowed(true, "", 1));
        assert_eq!(Policy::default().allowed.len(), 0);
    }

    #[test]
    fn a_list_has_an_end_and_so_has_a_while() {
        let names: Vec<String> = (0..600).map(|number| format!("N{number}")).collect();
        let policy = Policy::new(true, &names.join(" "), 5, 9_999_999);
        assert!(policy.allows("N499") && !policy.allows("N500"));
        assert_eq!(policy.window, Duration::from_secs(604_800));
        assert_eq!(Policy::new(true, "", 5, -3).window, Duration::from_secs(1));
        let long = "x".repeat(130);
        assert!(!Policy::new(true, &long, 5, 9).allows(&long));
    }

    #[test]
    fn a_track_is_allowed_with_all_of_its_tasks_or_with_one() {
        let policy = Policy::new(true, "season,winter:snow", 5, 60);
        assert!(policy.allows_task("season", "games"));
        assert!(policy.allows_task("winter", "snow"));
        assert!(!policy.allows_task("winter", "games"));
    }

    #[test]
    fn everybody_gets_only_so_much_in_a_while() {
        let policy = Policy::new(true, "Tag", 50, 60);
        let (mut rations, start) = (Rations::default(), Instant::now());
        let at = |seconds| start + Duration::from_secs(seconds);
        let tag = Ration::Achievement("Tag".to_owned());
        assert_eq!(rations.take(7, &tag, 30, &policy, at(0)), 30);
        assert_eq!(rations.take(7, &tag, 30, &policy, at(59)), 20);
        assert_eq!(rations.take(7, &tag, 1, &policy, at(59)), 0);
        assert_eq!(rations.take(8, &tag, 1, &policy, at(59)), 1);
        let track = Ration::Track("Tag".to_owned());
        assert_eq!(rations.take(7, &track, 5, &policy, at(59)), 5);
        assert_eq!(rations.take(7, &tag, 90, &policy, at(60)), 50);
        assert_eq!(rations.take(7, &tag, -1, &policy, at(200)), 0);
        assert_eq!(rations.take(0, &tag, 1, &policy, at(200)), 0);
    }

    #[test]
    fn nobody_new_gets_anything_when_there_are_too_many() {
        let policy = Policy::new(true, "Tag", 50, 60);
        let (mut rations, start) = (Rations::of(2), Instant::now());
        let tag = Ration::Achievement("Tag".to_owned());
        let mut take = |user, seconds| {
            let at = start + Duration::from_secs(seconds);
            rations.take(user, &tag, 1, &policy, at)
        };
        assert_eq!(
            [take(1, 0), take(2, 0), take(3, 0), take(1, 1)],
            [1, 1, 0, 1]
        );
        assert_eq!(take(3, 60), 1);
    }
}
