//! Watching videos of `YouTube` together in a room.
//!
//! Its owner says whether it is done there at all, and whoever has rights puts something on. The hotel shows nobody
//! anything: clients do, and are told what is on and who is watching.

pub mod packet;
pub mod records;
mod table;

use crate::chat::shorten;

/// How long the name of a video may be.
const LONGEST_VIDEO: usize = 100;
/// How long that of something to put on after it may be.
const LONGEST_NEXT: usize = 200;
/// How many of those there may be.
pub(crate) const MOST_NEXT: usize = 50;

/// What is on.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Showing {
    /// The video, or nothing.
    pub video: String,
    /// Who has put it on.
    pub by: String,
    /// What comes after it.
    pub next: Vec<String>,
}

/// A text as long as there is room for it. Of a sign that is cut in two a question mark is left.
pub(crate) fn cut(text: &str, longest: usize) -> String {
    let short = shorten(text, longest);
    let is_halved = short.len() < text.len() && short.encode_utf16().count() < longest;
    format!("{short}{}", if is_halved { "?" } else { "" })
}

impl Showing {
    /// What somebody puts on, as much of it as there is room for.
    #[must_use]
    pub fn new(video: &str, by: &str, next: &[String]) -> Self {
        let next = next.iter().take(MOST_NEXT);
        Self {
            video: cut(video, LONGEST_VIDEO),
            by: by.to_owned(),
            next: next.map(|item| cut(item, LONGEST_NEXT)).collect(),
        }
    }

    /// Whether anything is.
    #[must_use]
    pub const fn is_on(&self) -> bool {
        !self.video.is_empty()
    }
}

/// What is on in a room, and who is watching.
#[derive(Debug, Default)]
pub struct Cinema {
    showing: Showing,
    watchers: Crowd,
}

impl Cinema {
    /// What is on.
    #[must_use]
    pub const fn showing(&self) -> &Showing {
        &self.showing
    }

    /// Who is watching, in the order the emulator says it in.
    #[must_use]
    pub fn watchers(&self) -> Vec<i32> {
        self.watchers.places.iter().flatten().copied().collect()
    }

    /// Puts something on, or nothing.
    pub fn show(&mut self, showing: &Showing) {
        self.showing = if showing.is_on() {
            showing.clone()
        } else {
            Showing::default()
        };
    }

    /// Somebody watches, or no longer does. Says whether that is new.
    pub fn watch(&mut self, user: i32, watches: bool) -> bool {
        if watches {
            self.watchers.add(user)
        } else {
            self.watchers.remove(user)
        }
    }

    /// Somebody leaves the room, and what they have put on goes with them. Says whether that was so, and whether they
    /// were watching.
    pub fn leave(&mut self, user: i32, name: &str) -> (bool, bool) {
        let was_theirs = self.showing.is_on() && self.showing.by == name;
        if was_theirs {
            self.showing = Showing::default();
        }
        (was_theirs, self.watchers.remove(user))
    }
}

/// People as the emulator keeps them: in places by their number, of which there are twice as many when it gets full.
#[derive(Debug)]
struct Crowd {
    places: Vec<Vec<i32>>,
    count: usize,
}

impl Default for Crowd {
    fn default() -> Self {
        Self {
            places: vec![Vec::new(); 16],
            count: 0,
        }
    }
}

fn hash(user: i32) -> usize {
    let bits = user.cast_unsigned();
    usize::try_from(bits ^ (bits >> 16)).unwrap_or(usize::MAX)
}

impl Crowd {
    fn place(&mut self, user: i32) -> Option<&mut Vec<i32>> {
        let place = hash(user) & self.places.len().saturating_sub(1);
        self.places.get_mut(place)
    }

    fn add(&mut self, user: i32) -> bool {
        let Some(place) = self.place(user).filter(|place| !place.contains(&user)) else {
            return false;
        };
        place.push(user);
        self.count = self.count.saturating_add(1);
        if self.count.saturating_mul(4) >= self.places.len().saturating_mul(3) {
            self.grow();
        }
        true
    }

    fn remove(&mut self, user: i32) -> bool {
        let Some(place) = self.place(user) else {
            return false;
        };
        let Some(at) = place.iter().position(|&other| other == user) else {
            return false;
        };
        place.remove(at);
        self.count = self.count.saturating_sub(1);
        true
    }

    /// Those in one place go to two. The last of them that stay together keep their order, and the others come before
    /// them the other way round.
    fn grow(&mut self) {
        let bit = self.places.len();
        let is_high = |user: i32| hash(user) & bit != 0;
        let (mut low, mut high) = (Vec::new(), Vec::new());
        for place in std::mem::take(&mut self.places) {
            let last = place.last().copied().is_some_and(is_high);
            let alone = place.iter().rposition(|&user| is_high(user) != last);
            let (before, together) = place.split_at(alone.map_or(0, |at| at.saturating_add(1)));
            let turned = |high: bool| {
                before
                    .iter()
                    .rev()
                    .filter(move |&&user| is_high(user) == high)
            };
            let rest = |high: bool| together.iter().filter(move |_| last == high);
            low.push(turned(false).chain(rest(false)).copied().collect());
            high.push(turned(true).chain(rest(true)).copied().collect());
        }
        low.append(&mut high);
        self.places = low;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_somebody_has_put_on_goes_with_them() {
        let mut cinema = Cinema::default();
        cinema.show(&Showing::new("abc", "Ann", &[]));
        assert!(cinema.watch(1, true) && !cinema.watch(1, true));
        assert_eq!(cinema.leave(2, "ann"), (false, false));
        assert_eq!(cinema.leave(1, "Ann"), (true, true));
        assert_eq!(cinema.leave(1, "Ann"), (false, false));
        assert!(!cinema.showing().is_on());
    }

    #[test]
    fn what_is_too_long_is_cut() {
        let long = "é".repeat(250);
        let next = vec![long.clone(); 60];
        let showing = Showing::new(&long, "Ann", &next);
        assert_eq!(showing.video.chars().count(), 100);
        assert_eq!(showing.next.len(), 50);
        let halved = format!("{}😀", "a".repeat(99));
        assert!(Showing::new(&halved, "Ann", &[]).video.ends_with("a?"));
    }
}
