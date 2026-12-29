//! What people call furniture, as the client knows it.

use std::collections::HashMap;

use super::reader::{Entry, without_colour};
use crate::order::{hash_of, places_among};

/// The longest name and description that are kept.
const LONGEST: usize = 256;

/// The most pieces that are found by a part of their name.
const MOST_FOUND: usize = 200;

/// What the client knows of furniture, by its name in the database without a colour.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    /// In the order in which the emulator goes through them. The classname is the one they are found by.
    all: Vec<Entry>,
    places: HashMap<String, usize>,
}

impl Names {
    /// Puts what was read in order. What comes later counts for more.
    #[must_use]
    pub fn new(entries: &[Entry]) -> Self {
        let mut all: Vec<Entry> = Vec::new();
        let mut known: HashMap<String, usize> = HashMap::new();
        for entry in entries {
            let Some(classname) = without_colour(&entry.classname) else {
                continue;
            };
            let place = *known.entry(classname.clone()).or_insert(all.len());
            let entry = Entry {
                classname,
                name: without_odd_signs(&entry.name),
                description: without_odd_signs(&entry.description),
                ..*entry
            };
            match all.get_mut(place) {
                Some(older) => *older = entry,
                None => all.push(entry),
            }
        }
        let hashes = all.iter().map(|entry| hash_of(&entry.classname)).collect();
        let places = entries.len().saturating_mul(2).max(16).next_power_of_two();
        let order = places_among(hashes, places);
        let all: Vec<Entry> = order
            .into_iter()
            .filter_map(|at| all.get(at).cloned())
            .collect();
        let places = all.iter().enumerate();
        let places = places
            .map(|(at, entry)| (entry.classname.clone(), at))
            .collect();
        Self { all, places }
    }

    /// How many there are.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.all.len()
    }

    /// Whether there are none.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// What a piece is called.
    #[must_use]
    pub fn name(&self, classname: &str) -> Option<&str> {
        self.entry(&without_colour(classname)?)
            .map(|entry| entry.name.as_str())
    }

    fn entry(&self, classname: &str) -> Option<&Entry> {
        self.all.get(*self.places.get(classname)?)
    }

    /// What is new or called otherwise than before.
    #[must_use]
    pub fn since(&self, before: &Self) -> Vec<Entry> {
        let is_new = |entry: &&Entry| {
            before.entry(&entry.classname).is_none_or(|known| {
                known.name != entry.name || known.description != entry.description
            })
        };
        self.all.iter().filter(is_new).cloned().collect()
    }

    /// The names in the database of furniture whose name has this in it. Not all, when there are many.
    #[must_use]
    pub fn like(&self, part: &str) -> Vec<String> {
        let part = crate::soundboard::trim(part).to_lowercase();
        if part.is_empty() {
            return Vec::new();
        }
        let found = self.all.iter();
        let found = found.filter(|entry| entry.name.to_lowercase().contains(&part));
        found
            .take(MOST_FOUND)
            .map(|entry| entry.classname.clone())
            .collect()
    }
}

/// A name or description without what cannot be written, and with a percent sign that means nothing.
#[must_use]
pub fn without_odd_signs(text: &str) -> String {
    let mut kept = String::new();
    let mut left = LONGEST;
    for sign in text.chars().filter(|sign| !sign.is_control()) {
        let Some(after) = left.checked_sub(sign.len_utf16()) else {
            break;
        };
        left = after;
        kept.push(if sign == '%' { '％' } else { sign });
    }
    kept
}

#[cfg(test)]
mod tests {
    use polaris_game::furniture::Mount;

    use super::*;

    fn entry(classname: &str, name: &str) -> Entry {
        Entry {
            id: 1,
            classname: classname.to_owned(),
            mount: Mount::Floor,
            name: name.to_owned(),
            description: String::new(),
        }
    }

    #[test]
    fn furniture_has_the_last_name_it_was_given() {
        let names = Names::new(&[
            entry(" Chair*1", "a"),
            entry("sofa", "50%\n"),
            entry("chair", "B"),
        ]);
        assert_eq!(names.name("CHAIR*7"), Some("B"));
        assert_eq!(names.name("sofa"), Some("50％"));
        assert_eq!(names.name("*7"), None);
        assert_eq!(names.like(" b "), ["chair"]);
        assert_eq!(names.like(" "), Vec::<String>::new());

        let later = Names::new(&[
            entry("chair", "B"),
            entry("sofa", "Sofa"),
            entry("lamp", ""),
        ]);
        let new = later.since(&names);
        let new: Vec<_> = new.iter().map(|entry| entry.classname.as_str()).collect();
        assert_eq!(new.len(), 2);
        assert!(new.contains(&"sofa") && new.contains(&"lamp"));
    }

    #[test]
    fn a_long_name_is_cut() {
        assert_eq!(without_odd_signs(&"x".repeat(300)).len(), 256);
        assert_eq!(without_odd_signs(&"😀".repeat(200)).chars().count(), 128);
    }
}
