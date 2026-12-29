//! Noticing that a room is raided: many people it does not know come at once, or say a lot at once.

use std::collections::{HashMap, HashSet, VecDeque};

/// Within how many milliseconds people have to come.
const COMING: i64 = 60_000;
/// How many of them it takes, by how sensitive the room is.
const COMERS: [usize; 3] = [20, 12, 6];
/// Within how many milliseconds they have to say something.
const TALKING: i64 = 10_000;
/// How many lines of theirs it takes.
const LINES: [usize; 3] = [30, 20, 12];
/// And how many of them. One alone is held up by what holds up everybody who says too much.
const TALKERS: usize = 3;
/// For how long after somebody came what they say counts.
const NEWCOMER: i64 = 300_000;
/// How many arrivals and lines are kept in mind.
const MOST_EVENTS: usize = 256;
/// How many people are.
const MOST_PEOPLE: usize = 512;

/// What a raid was noticed by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// People who came.
    Entry,
    /// What they said.
    Chat,
}

impl Trigger {
    /// What the database calls it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Entry => "entry",
            Self::Chat => "chat",
        }
    }
}

/// What somebody who comes or says something comes down to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Sign {
    /// Nothing.
    Nothing,
    /// A raid has begun, and these take part in it.
    Begins(Trigger, Vec<i32>),
    /// There is one, and they take part in it.
    GoesOn,
}

/// A raid that is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    /// When it was, in milliseconds since 1970.
    pub ended: i64,
    /// How many took part.
    pub participants: i32,
    /// How many were shown out.
    pub shown_out: i32,
    /// How many were kept out.
    pub kept_out: i32,
}

type Events = VecDeque<(i64, i32)>;

/// What a room keeps in mind of it.
#[derive(Debug, Default)]
pub(super) struct Detector {
    comers: Events,
    lines: Events,
    newcomers: HashMap<i32, i64>,
    /// Who is kept out, until when.
    barred: HashMap<i32, i64>,
    participants: HashSet<i32>,
    /// When the raid was last seen to go on, if there is one.
    last_sign: Option<i64>,
    shown_out: i32,
    kept_out: i32,
}

fn threshold(of: [usize; 3], sensitivity: i32) -> usize {
    let place = usize::try_from(sensitivity).unwrap_or(0).min(2);
    of.get(place).copied().unwrap_or(usize::MAX)
}

fn keep(events: &mut Events, now: i64, user: i32) {
    if events.len() >= MOST_EVENTS {
        events.pop_front();
    }
    events.push_back((now, user));
}

fn forget(events: &mut Events, now: i64, lasts: i64) {
    while events
        .front()
        .is_some_and(|&(at, _)| now.saturating_sub(at) > lasts)
    {
        events.pop_front();
    }
}

/// Who they are of, once each, in order, after those who are known already.
fn people(events: &Events, mut known: Vec<i32>) -> Vec<i32> {
    for &(_, user) in events {
        if !known.contains(&user) {
            known.push(user);
        }
    }
    known
}

impl Detector {
    /// Somebody the room does not know has come.
    pub(super) fn enter(&mut self, user: i32, sensitivity: i32, now: i64, quiet: i64) -> Sign {
        self.prune(now);
        self.newcomers.insert(user, now);
        keep(&mut self.comers, now, user);
        if self.is_raided(now, quiet) {
            return self.goes_on(user, now);
        }
        if people(&self.comers, Vec::new()).len() >= threshold(COMERS, sensitivity) {
            return self.begins(Trigger::Entry, now);
        }
        Sign::Nothing
    }

    /// Somebody has said something. It only counts of those who have come lately.
    pub(super) fn say(&mut self, user: i32, sensitivity: i32, now: i64, quiet: i64) -> Sign {
        let came = self.newcomers.get(&user);
        if came.is_none_or(|&came| now.saturating_sub(came) > NEWCOMER) {
            return Sign::Nothing;
        }
        self.prune(now);
        keep(&mut self.lines, now, user);
        if self.is_raided(now, quiet) {
            return self.goes_on(user, now);
        }
        if self.lines.len() >= threshold(LINES, sensitivity)
            && people(&self.lines, Vec::new()).len() >= TALKERS
        {
            return self.begins(Trigger::Chat, now);
        }
        Sign::Nothing
    }

    /// Whether somebody takes part in the raid there is.
    pub(super) fn takes_part(&self, user: i32) -> bool {
        self.last_sign.is_some() && self.participants.contains(&user)
    }

    /// Whether there is a raid, which is over once the room has been quiet for so long.
    pub(super) fn is_raided(&self, now: i64, quiet: i64) -> bool {
        self.last_sign
            .is_some_and(|last| now.saturating_sub(last) < quiet)
    }

    /// Forgets a raid that is over, and says what it was.
    pub(super) fn calm_down(&mut self, now: i64, quiet: i64) -> Option<Summary> {
        let last = self.last_sign.filter(|_| !self.is_raided(now, quiet))?;
        self.close(last.saturating_add(quiet))
    }

    /// Ends the raid there is.
    pub(super) fn close(&mut self, now: i64) -> Option<Summary> {
        self.last_sign.take()?;
        let summary = Summary {
            ended: now,
            participants: i32::try_from(self.participants.len()).unwrap_or(i32::MAX),
            shown_out: std::mem::take(&mut self.shown_out),
            kept_out: std::mem::take(&mut self.kept_out),
        };
        self.participants.clear();
        self.comers.clear();
        self.lines.clear();
        Some(summary)
    }

    pub(super) const fn count_shown_out(&mut self) {
        self.shown_out = self.shown_out.saturating_add(1);
    }

    pub(super) const fn count_kept_out(&mut self) {
        self.kept_out = self.kept_out.saturating_add(1);
    }

    /// Keeps somebody out until then. With too many of them there already, it does not.
    pub(super) fn bar(&mut self, user: i32, now: i64, until: i64) {
        if self.barred.len() >= MOST_PEOPLE {
            self.barred.retain(|_, until| *until > now);
            if self.barred.len() >= MOST_PEOPLE {
                return;
            }
        }
        let barred = self.barred.entry(user).or_insert(until);
        *barred = until.max(*barred);
    }

    /// Whether somebody is kept out.
    pub(super) fn is_barred(&mut self, user: i32, now: i64) -> bool {
        let is_barred = self.barred.get(&user).is_some_and(|&until| until > now);
        if !is_barred {
            self.barred.remove(&user);
        }
        is_barred
    }

    fn goes_on(&mut self, user: i32, now: i64) -> Sign {
        self.last_sign = Some(now);
        self.participants.insert(user);
        Sign::GoesOn
    }

    fn begins(&mut self, trigger: Trigger, now: i64) -> Sign {
        self.last_sign = Some(now);
        (self.shown_out, self.kept_out) = (0, 0);
        let all = people(&self.lines, people(&self.comers, Vec::new()));
        self.participants = all.iter().copied().collect();
        Sign::Begins(trigger, all)
    }

    fn prune(&mut self, now: i64) {
        forget(&mut self.comers, now, COMING);
        forget(&mut self.lines, now, TALKING);
        if self.newcomers.len() >= MOST_PEOPLE {
            self.newcomers
                .retain(|_, came| now.saturating_sub(*came) <= NEWCOMER);
            if self.newcomers.len() >= MOST_PEOPLE {
                self.newcomers.clear();
            }
        }
    }
}
