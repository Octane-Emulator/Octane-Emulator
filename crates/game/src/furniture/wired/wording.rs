//! What extras have written into the messages of their stack.
//!
//! A message can have places in it such as `$(winner)`. An extra beside it says what is written there: the
//! name of somebody or of some furniture, or what a variable is for them. If there are several, it is the
//! first, or all of them with something in between.

use super::letters::{cut, length, on_one_line};
use super::source::{Picks, UserSource};
use super::variable::{HARD_SPACE, Holder, Subject};

/// The place for what somebody has said, which is there without any extra.
pub(crate) const SAID: &str = "trigger_text";

/// What stands for a name or a number in messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Insert {
    /// The name of the place. It is nowhere if that is empty.
    pub name: String,
    /// What is written there.
    pub what: Written,
    /// Whether that is all of it, and not only the first.
    pub is_every: bool,
    /// What is between each two.
    pub between: String,
}

/// What is written into a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    /// What people are called.
    People(UserSource),
    /// What furniture is.
    Furni(Picks),
    /// What a variable is.
    Number {
        /// The variable, and what has it.
        what: Subject,
        /// Whether it is what its number is called, if it is called anything.
        in_words: bool,
    },
}

/// Why something is no name for a place in a message, or nothing to write between two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertFault {
    /// There is nothing of the name, or too much.
    Length,
    /// There is something in it other than letters without accents, digits and lines below them.
    Syntax,
    /// It is the place for what somebody has said.
    Reserved,
    /// Nothing is to be between two.
    NothingBetween,
    /// Too much is.
    TooMuchBetween,
}

impl InsertFault {
    /// What whoever has typed it is told: a key into the client's own texts.
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::Length => "wiredfurni.error.placeholder.name_length",
            Self::Syntax => "wiredfurni.error.placeholder.name_syntax",
            Self::Reserved => "wiredfurni.error.placeholder.reserved",
            Self::NothingBetween => "wiredfurni.error.placeholder.delimiter_empty",
            Self::TooMuchBetween => "wiredfurni.error.placeholder.delimiter_length",
        }
    }
}

impl Insert {
    /// The longest name somebody can choose, in the client's units, and the most to be between two.
    const LONGEST_NAME: usize = 40;
    const MOST_BETWEEN: usize = 5;

    /// The same for what is in the database already.
    const LONGEST_STORED: usize = 32;
    /// The most to be between two that is kept there.
    pub(super) const MOST_KEPT_BETWEEN: usize = 16;

    /// Something nobody has set.
    pub(super) fn fresh(what: Written) -> Self {
        let between = match what {
            Written::Number { .. } => Self::USUALLY_BETWEEN,
            _ => "",
        };
        Self {
            name: String::new(),
            what,
            is_every: false,
            between: between.to_owned(),
        }
    }

    /// What is between two numbers unless somebody says otherwise.
    pub const USUALLY_BETWEEN: &str = ", ";

    /// The name somebody has typed, as it is kept if it can be one, `between` being what is to be between two
    /// if there can be several.
    pub(super) fn typed(typed: &str, between: Option<&str>) -> Result<String, InsertFault> {
        let name = typed.replace(['\r', '\n'], "");
        let name = unwrapped(&name).unwrap_or(&name).to_lowercase();
        Self::check(&name)?;
        match between.map(length) {
            Some(0) => Err(InsertFault::NothingBetween),
            Some(length) if length > Self::MOST_BETWEEN => Err(InsertFault::TooMuchBetween),
            _ => Ok(name),
        }
    }

    /// Whether a name in small letters can be one.
    pub(super) fn check(name: &str) -> Result<(), InsertFault> {
        if name.is_empty() || length(name) > Self::LONGEST_NAME {
            return Err(InsertFault::Length);
        }
        if !Self::is_plain(name) {
            return Err(InsertFault::Syntax);
        }
        if name == SAID {
            return Err(InsertFault::Reserved);
        }
        Ok(())
    }

    /// Whether there is nothing in a name but small letters without accents, digits and lines below them.
    pub(super) fn is_plain(name: &str) -> bool {
        let is_plain = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b'_');
        name.bytes().all(is_plain)
    }

    /// The name that was stored.
    #[must_use]
    pub fn stored_name(stored: &str) -> String {
        let name = on_one_line(stored.trim());
        cut(
            unwrapped(&name).map_or(&*name, str::trim),
            Self::LONGEST_STORED,
        )
    }

    /// What was stored to be between two.
    #[must_use]
    pub fn stored_between(stored: &str) -> String {
        Self::kept_between(stored, Self::MOST_KEPT_BETWEEN)
    }

    /// As much of what is to be between two as there is room for.
    pub(super) fn kept_between(between: &str, most: usize) -> String {
        cut(&on_one_line(between), most)
    }

    /// As much of what somebody has typed to be between two as is kept of it.
    pub(super) fn typed_between(&self, between: &str) -> String {
        let most = match self.what {
            Written::Number { .. } => Self::MOST_KEPT_BETWEEN,
            _ => Self::MOST_BETWEEN,
        };
        Self::kept_between(between, most)
    }

    /// The place in a message, as it is written there.
    pub(crate) fn place(&self) -> Option<String> {
        (!self.name.is_empty()).then(|| place(&self.name))
    }

    /// What is written for some things: one of them, or all.
    pub(crate) fn joined(&self, things: Vec<String>) -> String {
        if self.is_every {
            things.join(&self.between)
        } else {
            things.into_iter().next().unwrap_or_default()
        }
    }

    /// Whether it is about whoever set the trigger off, so that there is nothing to write if nobody did.
    pub(crate) const fn needs_somebody(&self) -> bool {
        match &self.what {
            Written::People(users) => {
                matches!(users, UserSource::Trigger | UserSource::Clicked)
            }
            Written::Furni(_) => false,
            Written::Number { what, .. } => {
                let is_theirs = matches!(what.users, UserSource::Trigger | UserSource::Clicked);
                matches!(what.holder, Holder::User) && is_theirs
            }
        }
    }

    /// The furniture that was picked for it.
    pub(super) const fn picks(&self) -> Option<&Picks> {
        match &self.what {
            Written::People(_) => None,
            Written::Furni(picks) => Some(picks),
            Written::Number { what, .. } => Some(&what.furni),
        }
    }

    pub(super) const fn picks_mut(&mut self) -> Option<&mut Picks> {
        match &mut self.what {
            Written::People(_) => None,
            Written::Furni(picks) => Some(picks),
            Written::Number { what, .. } => Some(&mut what.furni),
        }
    }
}

/// A place of some name, as it is written in a message.
pub(crate) fn place(name: &str) -> String {
    format!("$({name})")
}

/// The name in `$(...)`, if somebody has written it like that.
fn unwrapped(name: &str) -> Option<&str> {
    name.trim().strip_prefix("$(")?.strip_suffix(')')
}

/// A message that things are written into.
#[derive(Debug)]
pub(crate) struct Draft {
    text: String,
    /// How many places have been seen to.
    filled: usize,
}

impl Draft {
    /// How long a message can get by what is written into it, in the client's units.
    const LONGEST: usize = 1_000;

    /// How many places can be seen to.
    const MOST_FILLED: usize = 512;

    pub(crate) const fn new(text: String) -> Self {
        Self { text, filled: 0 }
    }

    /// Whether there is such a place in it.
    pub(crate) fn has(&self, place: &str) -> bool {
        self.text.contains(place)
    }

    /// Writes something wherever there is such a place, as far as there is room.
    pub(crate) fn write(&mut self, place: &str, words: &str) {
        self.text = cut(&self.text.replace(place, words), Self::LONGEST);
    }

    /// One more place has been seen to.
    pub(crate) const fn count(&mut self) {
        self.filled += 1;
    }

    /// Whether nothing more is written into it.
    pub(crate) fn is_full(&self) -> bool {
        self.filled >= Self::MOST_FILLED || length(&self.text) >= Self::LONGEST
    }

    /// The message as it is.
    pub(crate) fn into_text(self) -> String {
        self.text
    }

    /// The message with spaces that follow one another kept apart, which clients would make one of.
    pub(crate) fn into_spaced_text(self) -> String {
        let mut spaced = String::with_capacity(self.text.len());
        let mut letters = self.text.chars().peekable();
        let mut was_space = false;
        while let Some(letter) = letters.next() {
            let is_space = letter == ' ';
            if is_space && (was_space || letters.peek() == Some(&' ')) {
                spaced.push_str(HARD_SPACE);
            } else {
                spaced.push(letter);
            }
            was_space = is_space;
        }
        spaced
    }
}

#[cfg(test)]
mod tests {
    use super::{Draft, Insert, InsertFault};

    #[test]
    fn a_name_is_small_letters_digits_and_lines() {
        assert_eq!(Insert::typed(" $(Nome_1) ", None), Ok("nome_1".to_owned()));
        assert_eq!(Insert::typed(" nome", None), Err(InsertFault::Syntax));
        assert_eq!(Insert::typed("$()", None), Err(InsertFault::Length));
        let said = Insert::typed("Trigger_Text", Some(""));
        assert_eq!(said, Err(InsertFault::Reserved));
        let nothing = Insert::typed("nome", Some(""));
        assert_eq!(nothing, Err(InsertFault::NothingBetween));
        let much = Insert::typed("nome", Some("123456"));
        assert_eq!(much, Err(InsertFault::TooMuchBetween));
    }

    #[test]
    fn a_message_is_only_filled_as_far_as_there_is_room() {
        let mut draft = Draft::new("a$(x)b$(x)c".to_owned());
        draft.write("$(x)", &"y".repeat(600));
        assert!(draft.is_full());
        let text = draft.into_text();
        assert_eq!(text.len(), 1_000);
        assert_eq!(text.find('b'), Some(601));
    }

    #[test]
    fn only_spaces_that_follow_one_another_are_kept_apart() {
        let spaced = |text: &str| Draft::new(text.to_owned()).into_spaced_text();
        assert_eq!(spaced("a b  c "), "a b\u{a0}\u{a0}c ");
    }
}
