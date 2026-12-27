use std::collections::{BTreeMap, HashMap};

use crate::shop::in_open_map_order;

/// What comes of a call for help about something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Handling {
    /// The moderators see to it.
    #[default]
    Moderators,
    /// Whoever called is told something, and that is that.
    Reply,
    /// The same, and whoever it is about is ignored by them from then on.
    Ignore,
    /// Others who help in the hotel look at it.
    Guardians,
}

impl Handling {
    /// By what it goes, in the database and in the client.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Moderators => "mods",
            Self::Reply => "auto_reply",
            Self::Ignore => "auto_ignore",
            Self::Guardians => "guardians",
        }
    }

    /// What goes by this name. For anything else there are the moderators.
    #[must_use]
    pub fn named(name: &str) -> Self {
        match name {
            "auto_reply" => Self::Reply,
            "auto_ignore" => Self::Ignore,
            "guardians" => Self::Guardians,
            _ => Self::Moderators,
        }
    }
}

/// Something people call for help about.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Topic {
    /// Its number.
    pub id: i32,
    /// What the client calls it.
    pub name: String,
    /// What comes of it.
    pub handling: Handling,
    /// What whoever calls is told.
    pub reply: String,
    /// What is usually done about it, or 0.
    pub preset: i32,
}

/// Something that is usually done.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Preset {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// What whoever it is done to is told.
    pub message: String,
    /// For how many hours they are banned, if they are.
    pub ban: i32,
    /// For how many hours they are muted, if they are.
    pub mute: i32,
}

/// A heading that topics or presets are under.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heading<T> {
    /// Its number.
    pub id: i32,
    /// What it is called.
    pub name: String,
    /// What is under it.
    pub under: Vec<T>,
}

/// One of the steps by which it gets worse.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Step {
    /// Which.
    pub level: i32,
    /// What is done: `ALERT`, `MUTE` or `BAN`.
    pub kind: String,
    /// For how many hours.
    pub hours: i32,
    /// For how many days it counts.
    pub probation: i32,
}

/// What is written down of what moderators go by, in the order it is read.
#[derive(Debug, Clone, Default)]
pub struct Manual {
    /// What they may send somebody with a click.
    pub for_people: Vec<String>,
    /// The same for a whole room.
    pub for_rooms: Vec<String>,
    /// What is usually done.
    pub presets: Vec<Heading<Preset>>,
    /// What people call for help about.
    pub topics: Vec<Heading<Topic>>,
    /// How it gets worse.
    pub steps: Vec<Step>,
}

/// What moderators go by.
#[derive(Debug, Clone, Default)]
pub struct Handbook {
    /// What they may send somebody with a click.
    pub for_people: Vec<String>,
    /// The same for a whole room.
    pub for_rooms: Vec<String>,
    /// The headings of what is usually done.
    pub headings: Vec<String>,
    /// What people call for help about, as the client lists it.
    pub topics: Vec<Heading<Topic>>,
    presets: HashMap<i32, Preset>,
    steps: BTreeMap<i32, Step>,
}

/// Puts what has a number in the order the emulator comes by it. The last with a number counts, and
/// 0 comes before all others.
fn in_open_order<T>(all: Vec<T>, number: impl Fn(&T) -> i32) -> Vec<T> {
    let numbers = all.iter().map(&number).filter(|&number| number != 0);
    let order = in_open_map_order(numbers);
    let mut last: HashMap<i32, T> = all.into_iter().map(|one| (number(&one), one)).collect();
    let numbers = [0].into_iter().chain(order);
    numbers.filter_map(|number| last.remove(&number)).collect()
}

/// The place a Java text has in a map: what its characters make, with the upper half in the lower.
fn hash(text: &str) -> u32 {
    let hash = text.encode_utf16().fold(0_u32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(unit.into())
    });
    hash ^ hash.wrapping_shr(16)
}

/// Puts texts in the order a set of them has in the emulator, each once.
fn in_set_order(texts: Vec<String>) -> Vec<String> {
    let mut once: Vec<String> = Vec::new();
    for text in texts {
        if !once.contains(&text) {
            once.push(text);
        }
    }
    let mut size = 16_usize;
    while once.len() > size.saturating_mul(3).div_euclid(4) {
        size = size.saturating_mul(2);
    }
    // What falls on one place stays in the order it came.
    once.sort_by_key(|text| {
        let hash = usize::try_from(hash(text)).unwrap_or(0);
        hash.checked_rem(size)
    });
    once
}

impl Handbook {
    /// Puts what is written down in order.
    #[must_use]
    pub fn new(manual: Manual) -> Self {
        let presets = in_open_order(manual.presets, |heading| heading.id);
        let mut topics = in_open_order(manual.topics, |heading| heading.id);
        for heading in &mut topics {
            let under = std::mem::take(&mut heading.under);
            heading.under = in_open_order(under, |topic| topic.id);
        }
        let headings = presets.iter().map(|heading| heading.name.clone()).collect();
        let mut known = HashMap::new();
        for preset in presets.into_iter().flat_map(|heading| heading.under) {
            known.entry(preset.id).or_insert(preset);
        }
        Self {
            for_people: in_set_order(manual.for_people),
            for_rooms: in_set_order(manual.for_rooms),
            headings,
            topics,
            presets: known,
            steps: manual
                .steps
                .into_iter()
                .map(|step| (step.level, step))
                .collect(),
        }
    }

    /// The topic of this number.
    #[must_use]
    pub fn topic(&self, id: i32) -> Option<&Topic> {
        let mut topics = self.topics.iter().flat_map(|heading| &heading.under);
        topics.find(|topic| topic.id == id)
    }

    /// What is usually done about something.
    #[must_use]
    pub fn preset_for(&self, topic: Option<&Topic>) -> Option<&Preset> {
        self.presets.get(&topic?.preset)
    }

    /// The step of this level.
    #[must_use]
    pub fn step(&self, level: i32) -> Option<&Step> {
        self.steps.get(&level)
    }

    /// The step after this one. Whoever is at the highest stays there. `None` when there are none.
    #[must_use]
    pub fn step_after(&self, level: i32) -> Option<&Step> {
        let next = self.steps.range(..=level.saturating_add(1));
        next.last().map(|(_, step)| step)
    }
}

#[cfg(test)]
mod tests {
    use super::{Handbook, Handling, Manual, Step, in_open_order, in_set_order};

    #[test]
    fn a_step_too_far_is_the_highest_there_is() {
        let step = |level| Step {
            level,
            ..Step::default()
        };
        let book = Handbook::new(Manual {
            steps: vec![step(1), step(2), step(5)],
            ..Manual::default()
        });
        let after = |level| book.step_after(level).map(|step| step.level);
        assert_eq!(after(-1), None);
        assert_eq!(after(0), Some(1));
        assert_eq!(after(1), Some(2));
        assert_eq!(after(2), Some(2));
        assert_eq!(after(4), Some(5));
        assert_eq!(after(9), Some(5));
        assert_eq!(after(i32::MAX), Some(5));
    }

    #[test]
    fn of_two_with_one_number_the_last_counts() {
        let all = in_open_order(vec![(0, 'a'), (7, 'b'), (0, 'c'), (7, 'd')], |one| one.0);
        assert_eq!(all, [(0, 'c'), (7, 'd')]);
        let set = in_set_order(vec!["a".to_owned(), "b".to_owned(), "a".to_owned()]);
        assert_eq!(set, ["a", "b"]);
    }

    #[test]
    fn whatever_nobody_knows_is_for_the_moderators() {
        for handling in [
            Handling::Moderators,
            Handling::Reply,
            Handling::Ignore,
            Handling::Guardians,
        ] {
            assert_eq!(Handling::named(handling.name()), handling);
        }
        assert_eq!(Handling::named(""), Handling::Moderators);
    }
}
