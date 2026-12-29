//! What everybody in a room watches together.
//!
//! The owner of a room says whether there is anything of the sort in it. Then whoever has rights there can start a
//! video for everybody, and boxes can. The clients play it by themselves; the hotel only remembers what is on, for
//! those who come in later, and who has their window open. When whoever has started it leaves, it is over.

pub mod packet;

use std::collections::BTreeSet;

/// How long the number of a video is at most, in the units clients count letters in.
const LONGEST: usize = 100;

/// How long one in a list is.
const LONGEST_IN_LIST: usize = 200;

/// How many there are in a list at most.
pub(crate) const MOST: usize = 50;

/// A video that is on in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Showing {
    /// Its number, as clients know it.
    pub video: String,
    /// Who has started it.
    pub by: i32,
    /// What they are called.
    pub name: String,
    /// What is on after it.
    pub list: Vec<String>,
}

impl Showing {
    /// What somebody of this name starts, as far as it is not too long. `None` ends what is on.
    #[must_use]
    pub fn started(video: &str, (by, name): (i32, &str), list: Vec<String>) -> Option<Self> {
        (!video.is_empty()).then(|| Self {
            video: cut(video, LONGEST),
            by,
            name: name.to_owned(),
            list,
        })
    }

    /// A list of videos, as far as it is not too long.
    #[must_use]
    pub fn listed(list: Vec<String>) -> Vec<String> {
        let list = list.into_iter().take(MOST);
        list.map(|video| cut(&video, LONGEST_IN_LIST)).collect()
    }
}

/// What is on in a room, and who watches.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Watching {
    /// What is on, if anything is.
    pub(crate) showing: Option<Showing>,
    /// Who has their window open, by their numbers.
    pub(crate) watchers: BTreeSet<i32>,
}

impl Watching {
    /// Somebody opens their window, or closes it. Says whether they had not before.
    pub(crate) fn watch(&mut self, user: i32, watches: bool) -> bool {
        if watches {
            self.watchers.insert(user)
        } else {
            self.watchers.remove(&user)
        }
    }

    /// Somebody leaves. Says whether nothing is on any more because of that.
    pub(crate) fn ends_with(&mut self, user: i32) -> bool {
        self.showing.take_if(|showing| showing.by == user).is_some()
    }
}

/// The beginning of a text that has so many units at most. A letter that is two of them is not taken apart.
fn cut(text: &str, longest: usize) -> String {
    let mut length = 0;
    let letters = text.chars().take_while(|letter| {
        length += letter.len_utf16();
        length <= longest
    });
    letters.collect()
}

#[cfg(test)]
mod tests {
    use super::{Showing, Watching};

    #[test]
    fn a_video_is_no_longer_than_it_can_be() {
        let list = Showing::listed(vec!["b".repeat(300); 60]);
        assert_eq!(list.len(), 50);
        assert!(list.iter().all(|video| video.len() == 200));
        let showing = Showing::started(&"a".repeat(101), (7, "anna"), list);
        assert_eq!(showing.map(|showing| showing.video.len()), Some(100));
        assert_eq!(Showing::started("", (7, "anna"), Vec::new()), None);
    }

    #[test]
    fn it_is_over_when_whoever_has_started_it_leaves() {
        let mut watching = Watching {
            showing: Showing::started("abc", (7, "anna"), Vec::new()),
            ..Watching::default()
        };
        assert!(!watching.ends_with(8));
        assert!(watching.showing.is_some());
        assert!(watching.ends_with(7));
        assert_eq!(watching.showing, None);
        assert!(!watching.ends_with(7));
    }

    #[test]
    fn nobody_opens_their_window_twice() {
        let mut watching = Watching::default();
        assert!(watching.watch(7, true));
        assert!(!watching.watch(7, true));
        assert!(watching.watch(7, false));
        assert!(!watching.watch(7, false));
    }
}
