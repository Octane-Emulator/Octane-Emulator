//! What there is to know of how wired gets on in a room.
//!
//! Whoever builds with it can look into this in the creator tools: how much it does of what it may, what it has been
//! kept from, how long stacks take, and what boxes have written down. It is kept while the room is open and gone with it.
//!
//! The room tells it the time whenever something happens. A window goes by the time of the room, so what there is time
//! left for is the same whenever the same is done. How long stacks take is measured, and nothing is ever decided by that.

pub(super) mod packet;
mod report;
mod rules;
mod unmet;

use std::collections::{BTreeMap, VecDeque};

pub use crate::furniture::wired::LogLevel;
pub use report::{LogQuery, MonitorWish};
pub use rules::MonitorRules;
pub(super) use unmet::Unmet;

/// How many lines are kept, of all sorts together.
const MOST_LINES: usize = 200;

/// How many bytes what is written in them may have together, so that all of them fit into one packet with the rest of what
/// is told. Only long lines in letters that take several bytes come to so much.
const MOST_WRITTEN: usize = 300_000;

/// What there can be to say about the wired of a room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// It was to do more than it may.
    TooMuchWork,
    /// More was to wait than can.
    TooMuchWaits,
    /// Stacks have taken too long.
    TooSlow,
    /// It has had too much to do for a while.
    Heavy,
    /// It has been stopped.
    Stopped,
    /// One thing has led to another too often.
    TooDeep,
    /// A stack has gone off with nothing or nobody to be about.
    NothingThere,
    /// Something waits for what cannot happen in the room.
    OutOfReach,
    /// A box has written something down.
    Written,
    /// Something could not be put down.
    NotPlaced,
    /// Something could not be given another variable.
    TooManyVariables,
    /// Nothing has come of a deal.
    DealFailed,
    /// More extras show variables than there may be.
    TooManyGauges,
}

impl Trouble {
    /// All of them, as clients are told of them.
    pub const ALL: [Self; 13] = [
        Self::TooMuchWork,
        Self::TooMuchWaits,
        Self::TooSlow,
        Self::Heavy,
        Self::Stopped,
        Self::TooDeep,
        Self::NothingThere,
        Self::OutOfReach,
        Self::Written,
        Self::NotPlaced,
        Self::TooManyVariables,
        Self::DealFailed,
        Self::TooManyGauges,
    ];

    /// What clients call it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooMuchWork => "EXECUTION_CAP",
            Self::TooMuchWaits => "DELAYED_EVENTS_CAP",
            Self::TooSlow => "EXECUTOR_OVERLOAD",
            Self::Heavy => "MARKED_AS_HEAVY",
            Self::Stopped => "KILLED",
            Self::TooDeep => "RECURSION_TIMEOUT",
            Self::NothingThere => "NO_TARGETS",
            Self::OutOfReach => "UNREACHABLE",
            Self::Written => "WIRED_LOG",
            Self::NotPlaced => "PLACEMENT_FAILED",
            Self::TooManyVariables => "TOO_MANY_VARIABLES",
            Self::DealFailed => "TRANSACTION_FAILURE",
            Self::TooManyGauges => "VARIABLE_FX_LIMIT",
        }
    }

    /// How grave it is. A box says so itself of what it writes down.
    #[must_use]
    pub const fn level(self) -> LogLevel {
        match self {
            Self::Written => LogLevel::Note,
            Self::Heavy | Self::NothingThere | Self::OutOfReach | Self::NotPlaced => {
                LogLevel::Warning
            }
            _ => LogLevel::Error,
        }
    }
}

/// What something is about: a name, and the number of a piece of furniture, or `0`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct About {
    /// What it is called.
    pub name: String,
    /// Which piece it is, if it is one.
    pub item: i32,
}

impl About {
    /// About a piece that is called this.
    #[must_use]
    pub fn new(name: &str, item: i32) -> Self {
        Self {
            name: tidy(name),
            item: item.max(0),
        }
    }

    /// About something that is no piece of furniture.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self::new(name, 0)
    }
}

/// A text without what is empty at either end of it.
fn tidy(text: &str) -> String {
    let is_empty = |letter: char| letter <= ' ';
    text.trim_matches(is_empty).to_owned()
}

/// How often something has come up, and what was said the last time.
#[derive(Debug, Clone, Default)]
struct Tally {
    count: u32,
    /// When it was last, in thousandths of a second since 1970.
    last: i64,
    why: String,
    about: About,
}

/// Something that has come up.
#[derive(Debug, Clone)]
struct Line {
    trouble: Trouble,
    level: LogLevel,
    /// When, in thousandths of a second since 1970.
    at: i64,
    why: String,
    about: About,
}

impl Line {
    /// What it reads in the log: what a box has written, or what has come up, about what and why.
    fn text(&self) -> String {
        if self.trouble == Trouble::Written {
            return self.why.clone();
        }
        let About { name, item } = &self.about;
        let about = match (name.as_str(), item) {
            ("", _) => String::new(),
            (name, 0) => format!(" [{name}]"),
            (name, item) => format!(" [{name}#{item}]"),
        };
        let between = if self.why.is_empty() { "" } else { ": " };
        format!("{}{about}{between}{}", self.trouble.name(), self.why)
    }

    /// How many bytes what is written in it has.
    const fn length(&self) -> usize {
        self.why.len().saturating_add(self.about.name.len())
    }
}

/// What there has been in the window that is not over yet.
#[derive(Debug, Clone, Default)]
struct Window {
    /// When it began, if any has.
    since: Option<i64>,
    /// How much work has been done.
    work: u32,
    /// How much was to be done, with what there was no time left for.
    asked: u32,
    /// How many stacks have gone off, and how long that took in thousandths of a second, all together.
    runs: u32,
    took: u64,
    /// How long one took, on the whole and at most.
    average: u32,
    peak: u32,
    /// The one that took longest.
    slowest: About,
    why: String,
}

/// So many of some, as whole hundredths of all there can be, or as the average of some: rounded, and up from half way.
fn rounded(some: u64, of: u64) -> u32 {
    let of = of.max(1);
    let doubled = some.saturating_mul(2).saturating_add(of);
    u32::try_from(doubled.div_euclid(of.saturating_mul(2))).unwrap_or(u32::MAX)
}

fn percent(some: u32, of: u32) -> u32 {
    rounded(u64::from(some) * 100, of.into())
}

/// One reason after another. One that is empty is none, and one is not given twice.
fn joined(one: &str, other: &str) -> String {
    let one = tidy(one);
    match (one.as_str(), other) {
        ("", other) => other.to_owned(),
        (one, other) if one == other => one.to_owned(),
        (one, other) => format!("{one}. {other}"),
    }
}

/// Watches over the wired of a room.
#[derive(Debug, Clone)]
pub struct Monitor {
    rules: MonitorRules,
    window: Window,
    /// How many effects wait, or lots of them that go off together.
    waiting: u32,
    /// How many windows in a row were too much, and in how many stacks took too long.
    busy_windows: u32,
    slow_windows: u32,
    is_heavy: bool,
    /// Until when wired does nothing, in thousandths of a second since 1970.
    stopped_until: i64,
    /// How often each has come up, in the order of [`Trouble::ALL`].
    tallies: [Tally; Trouble::ALL.len()],
    /// How often whoever has rights has been told that a box cannot do something, by the key of what they read, and when
    /// that was last.
    failures: BTreeMap<&'static str, (u32, i64)>,
    /// What has come up, the last first.
    lines: VecDeque<Line>,
}

impl Default for Monitor {
    fn default() -> Self {
        Self::new(MonitorRules::default())
    }
}

impl Monitor {
    /// One that goes by these rules.
    #[must_use]
    pub fn new(rules: MonitorRules) -> Self {
        Self {
            rules: rules.settled(),
            window: Window::default(),
            waiting: 0,
            busy_windows: 0,
            slow_windows: 0,
            is_heavy: false,
            stopped_until: 0,
            tallies: Default::default(),
            failures: BTreeMap::new(),
            lines: VecDeque::new(),
        }
    }

    /// What it goes by.
    #[must_use]
    pub const fn rules(&self) -> &MonitorRules {
        &self.rules
    }

    /// Comes to a time. Each window that is over by then has been too much or not.
    ///
    /// Nothing happens in those that nobody has asked for anything in, so no more of them are gone through than make a
    /// difference.
    pub fn come_to(&mut self, now: i64) {
        let Some(since) = self.window.since else {
            self.window.since = Some(now);
            return;
        };
        let length = i64::from(self.rules.window);
        let over = now.saturating_sub(since).div_euclid(length);
        if over < 1 {
            return;
        }
        let telling = self.rules.busy_windows.max(self.rules.slow_windows);
        let telling = i64::from(telling).saturating_add(1).min(over);
        for ended in 1..=telling {
            self.close_window(since.saturating_add(ended.saturating_mul(length)));
            self.window = Window::default();
        }
        self.window.since = Some(since.saturating_add(over.saturating_mul(length)));
    }

    /// A window is over at this time.
    fn close_window(&mut self, at: i64) {
        let rules = self.rules;
        let work = percent(self.window.asked, rules.work);
        let waiting = percent(self.waiting, rules.waiting);
        let window = &self.window;
        let is_slow =
            window.runs > 0 && (window.average >= rules.average || window.peak >= rules.peak);
        if is_slow {
            self.slow_windows = self.slow_windows.saturating_add(1);
            if self.slow_windows >= rules.slow_windows {
                let (why, about) = (self.slowness(), self.window.slowest.clone());
                self.report(Trouble::TooSlow, at, &why, about);
            }
        } else {
            self.slow_windows = 0;
        }

        if work < rules.busy_percent && waiting < rules.waiting_percent && !is_slow {
            self.busy_windows = 0;
            self.is_heavy = false;
            return;
        }
        self.busy_windows = self.busy_windows.saturating_add(1);
        if !self.is_heavy && self.busy_windows >= rules.busy_windows {
            self.is_heavy = true;
            let why = format!(
                "Room stayed above heavy thresholds for {} consecutive window(s): \
                 usage {work}%/{}%, delayed {waiting}%/{}%, overload {}",
                self.busy_windows,
                rules.busy_percent,
                rules.waiting_percent,
                if is_slow { "yes" } else { "no" },
            );
            let about = if is_slow {
                self.window.slowest.clone()
            } else {
                About::default()
            };
            self.report(Trouble::Heavy, at, &why, about);
        }
    }

    /// What there is to say of a window in which stacks took too long.
    fn slowness(&self) -> String {
        let (window, rules) = (&self.window, &self.rules);
        let why = format!(
            "Average execution {}ms (limit {}ms), peak {}ms (limit {}ms) across {} execution(s) in {}ms window",
            window.average, rules.average, window.peak, rules.peak, window.runs, rules.window,
        );
        joined(&window.why, &why)
    }

    /// Whether there would be time left for so much work.
    pub fn has_time_for(&mut self, work: u32, now: i64) -> bool {
        self.come_to(now);
        self.window.work.saturating_add(work) <= self.rules.work
    }

    /// So much work has been done, which nobody could tell before.
    pub fn has_done(&mut self, work: u32, now: i64) {
        self.come_to(now);
        self.window.work = self.window.work.saturating_add(work);
        self.window.asked = self.window.asked.saturating_add(work);
    }

    /// Whether there is time left for so much work. If there is not, that is noted, with `why` it was to be done and what
    /// it is about.
    pub fn admits(&mut self, work: u32, now: i64, why: impl FnOnce() -> (String, About)) -> bool {
        if self.has_time_for(work, now) {
            self.has_done(work, now);
            return true;
        }
        self.window.asked = self.window.asked.saturating_add(work);
        let (why, about) = why();
        let much = format!(
            "Estimated stack cost {work} would exceed usage budget {}/{} in {}ms window",
            self.window.asked, self.rules.work, self.rules.window,
        );
        self.report(Trouble::TooMuchWork, now, &joined(&why, &much), about);
        false
    }

    /// Whether one more lot of effects may wait. If not, that is noted.
    pub fn admits_wait(&mut self, now: i64, why: impl FnOnce() -> (String, About)) -> bool {
        self.come_to(now);
        if self.waiting < self.rules.waiting {
            self.waiting += 1;
            return true;
        }
        let (why, about) = why();
        let much = format!(
            "Pending delayed events would exceed queue {}/{}",
            self.waiting.saturating_add(1),
            self.rules.waiting,
        );
        self.report(Trouble::TooMuchWaits, now, &joined(&why, &much), about);
        false
    }

    /// Has wired do nothing for as long as the rules say.
    pub fn stop(&mut self, now: i64, why: &str, about: About) {
        self.come_to(now);
        self.stopped_until = now.saturating_add(self.rules.stops_for.into());
        self.report(Trouble::Stopped, now, why, about);
    }

    /// Whether it is to do nothing at this time.
    #[must_use]
    pub const fn is_stopped(&self, now: i64) -> bool {
        now < self.stopped_until
    }

    /// One of them does not wait any longer.
    pub const fn end_wait(&mut self) {
        self.waiting = self.waiting.saturating_sub(1);
    }

    /// A stack has gone off, which took so many thousandths of a second.
    pub fn has_run(&mut self, took: u32, now: i64, why: impl FnOnce() -> (String, About)) {
        self.come_to(now);
        let window = &mut self.window;
        window.took = window.took.saturating_add(took.into());
        window.runs = window.runs.saturating_add(1);
        window.average = rounded(window.took, window.runs.into());
        if took >= window.peak {
            window.peak = took;
            (window.why, window.slowest) = why();
        }
    }

    /// Something has come up.
    pub fn report(&mut self, trouble: Trouble, now: i64, why: &str, about: About) {
        self.note(trouble, trouble.level(), now, why, about);
    }

    /// A box writes something down.
    pub fn write(&mut self, level: LogLevel, now: i64, text: &str, about: About) {
        self.note(Trouble::Written, level, now, text, about);
    }

    fn note(&mut self, trouble: Trouble, level: LogLevel, now: i64, why: &str, about: About) {
        let why = tidy(why);
        if let Some(tally) = self.tallies.get_mut(trouble as usize) {
            tally.count = tally.count.saturating_add(1);
            tally.last = now;
            tally.why.clone_from(&why);
            tally.about = about.clone();
        }
        self.lines.push_front(Line {
            trouble,
            level,
            at: now,
            why,
            about,
        });
        while self.is_full() {
            // What boxes write makes room among itself, so that a talkative one does not push out what has gone wrong.
            let is_written = |line: &Line| line.trouble == Trouble::Written;
            let oldest = self.lines.iter().rposition(is_written);
            match oldest.filter(|_| trouble == Trouble::Written) {
                Some(oldest) => self.lines.remove(oldest),
                None => self.lines.pop_back(),
            };
        }
    }

    /// Whether there are more lines than are kept.
    fn is_full(&self) -> bool {
        let written = self.lines.iter().map(Line::length).sum::<usize>();
        self.lines.len() > MOST_LINES || written > MOST_WRITTEN
    }

    /// Forgets what has come up. How busy the room is stays as it is.
    pub fn clear(&mut self) {
        self.tallies = Default::default();
        self.failures.clear();
        self.lines.clear();
    }

    /// Whoever has rights is told that a box cannot do something. That is only counted, and in no line.
    pub fn count_failure(&mut self, key: &'static str, now: i64) {
        let (count, last) = self.failures.entry(key).or_default();
        *count = count.saturating_add(1);
        *last = now;
    }

    fn tally(&self, trouble: Trouble) -> Option<&Tally> {
        self.tallies.get(trouble as usize)
    }
}
