//! The words that somebody does not want to read, and those that nobody says in a room.

use crate::navigator::{cut, trim};

/// How long a word may be.
const LONGEST: usize = 25;
/// How many somebody may have.
const MOST_OWN: usize = 100;
/// How many a room may have.
const MOST_IN_ROOM: usize = 200;

/// A word somebody does not want to read, as it is looked for, if there is anything left of it.
#[must_use]
pub fn own_word(word: &str) -> Option<String> {
    let word = trim(word).to_lowercase();
    let word = cut(&word, LONGEST);
    (!word.is_empty()).then(|| word.to_owned())
}

/// The word as it is kept of one that [`own_word`] has made and that somebody is told of. The reference
/// implementation does it twice over, which takes off what was blank where the word has been cut.
#[must_use]
pub fn as_kept(word: &str) -> String {
    own_word(word).unwrap_or_default()
}

/// A word nobody is to say in a room, if there is anything left of it.
#[must_use]
pub fn room_word(word: &str) -> Option<String> {
    let word = cut(trim(word), LONGEST);
    (!word.is_empty()).then(|| word.to_owned())
}

/// Adds a word that [`own_word`] has made to somebody's own. `false` when they have it, or too many.
pub fn add_own(words: &mut Vec<String>, word: &str) -> bool {
    add(words, word, MOST_OWN)
}

/// Adds a word that [`room_word`] has made to those of a room. `false` when it has it, or too many.
pub fn add_to_room(words: &mut Vec<String>, word: &str) -> bool {
    add(words, word, MOST_IN_ROOM)
}

fn add(words: &mut Vec<String>, word: &str, most: usize) -> bool {
    let has_space = words.len() < most && words.iter().all(|other| other != word);
    if has_space {
        words.push(word.to_owned());
    }
    has_space
}

/// Takes a word away. `false` when it was not there.
pub fn take(words: &mut Vec<String>, word: &str) -> bool {
    let before = words.len();
    words.retain(|other| other != word);
    words.len() < before
}
