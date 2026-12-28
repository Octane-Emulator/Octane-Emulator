//! Boxes that have others go off through Links, in the same room or in another.
//!
//! What goes through one is a [`Parcel`]: a message, or a frame, which is some texts that each have a key. Which Link hears
//! which is for the owner of both to say, and nothing a box knows of.

use std::sync::Arc;

use super::letters::length;
use super::source::{FurniSource, Picks};
use super::variable::{NameFault, Subject};
use super::wording::{Insert, InsertFault};
use crate::furniture::ItemId;

/// The most rows that go through a Link at once.
pub(super) const MOST_ROWS: usize = 12;

/// The longest key of a row, in the client's units.
const LONGEST_KEY: usize = 40;

/// The longest message, and the longest text in a row, in bytes.
pub(super) const LONGEST_MESSAGE: usize = 1_000;
pub(super) const LONGEST_VALUE: usize = 200;

/// What goes through a Link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parcel {
    /// A message.
    Message(Arc<str>),
    /// A frame: texts, each by its key. No key is there twice.
    Frame(Arc<[(String, String)]>),
}

impl Parcel {
    /// As much of a message as goes through.
    #[must_use]
    pub fn message(text: &str) -> Self {
        Self::Message(shortened(text, LONGEST_MESSAGE).into())
    }

    /// Texts by their keys, as much of each as goes through. Of two with the same key the last counts.
    #[must_use]
    pub fn frame(rows: impl IntoIterator<Item = (String, String)>) -> Self {
        let mut all: Vec<(String, String)> = Vec::new();
        for (key, text) in rows {
            let text = shortened(&text, LONGEST_VALUE).to_owned();
            match all.iter_mut().find(|(other, _)| *other == key) {
                Some((_, other)) => *other = text,
                None => all.push((key, text)),
            }
        }
        all.truncate(MOST_ROWS);
        Self::Frame(all.into())
    }
}

/// A message that an effect sends through Links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    /// The Links.
    pub links: Picks,
    /// What was typed for it.
    pub text: String,
    /// Whether it says that, and not what the trigger has heard.
    pub is_typed: bool,
}

/// Texts that an effect sends through Links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// The Links.
    pub links: Picks,
    /// What it sends.
    pub rows: Vec<Row>,
    /// The furniture that was picked for whichever rows are about some.
    pub furni: Vec<ItemId>,
}

/// One text of a [`Frame`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The key it goes by.
    pub key: String,
    /// What it is.
    pub worth: Worth,
    /// The number that was typed for it, whatever it is.
    pub number: i32,
    /// The variable it is about if it is about one, and what has that.
    pub what: Subject,
}

/// What a [`Row`] says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Worth {
    /// The number that was typed.
    Number,
    /// What the variable is.
    Variable,
    /// What that is called.
    InWords,
    /// A text that things can be written into.
    Text(String),
}

impl Worth {
    /// What the client knows by a number, with what was typed for it, if there is any such.
    #[must_use]
    pub fn of(number: i32, text: &str) -> Option<Self> {
        Some(match number {
            0 => Self::Number,
            1 => Self::Variable,
            2 => Self::InWords,
            3 => Self::Text(text.to_owned()),
            _ => return None,
        })
    }

    /// The number the client knows it by.
    #[must_use]
    pub const fn number(&self) -> i32 {
        match self {
            Self::Number => 0,
            Self::Variable => 1,
            Self::InWords => 2,
            Self::Text(_) => 3,
        }
    }

    /// What was typed for it.
    #[must_use]
    pub fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::Number | Self::Variable | Self::InWords => "",
        }
    }
}

/// What a trigger makes of the texts that come out of its Links.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Intake {
    /// The Links.
    pub links: Vec<ItemId>,
    /// What it takes, and what each is to be.
    pub rows: Vec<Taken>,
}

/// One text a trigger takes, and what it is in its stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    /// The key it goes by.
    pub key: String,
    /// Whether it is a variable there, and not something written into messages.
    pub is_variable: bool,
    /// The name of the place in messages it is written in.
    pub place: String,
    /// The box that makes the variable.
    pub variable: Option<ItemId>,
}

/// The Links an extra has the effects beside it send through as well.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Speaker {
    /// The Links.
    pub links: Vec<ItemId>,
    /// Whether messages go through them.
    pub messages: bool,
    /// Whether frames do.
    pub frames: bool,
}

impl Default for Speaker {
    fn default() -> Self {
        Self {
            links: Vec::new(),
            messages: true,
            frames: true,
        }
    }
}

impl Letter {
    /// One that nobody has written yet.
    pub(super) fn fresh() -> Self {
        Self {
            links: picked(),
            text: String::new(),
            is_typed: false,
        }
    }

    /// As much of a text that is stored as goes through a Link.
    #[must_use]
    pub fn stored(text: &str) -> String {
        shortened(text, LONGEST_MESSAGE).to_owned()
    }
}

impl Frame {
    /// One with nothing in it.
    pub(super) fn fresh() -> Self {
        Self {
            links: picked(),
            rows: Vec::new(),
            furni: Vec::new(),
        }
    }

    /// As many of the rows that are stored as there can be, without those whose key is none.
    #[must_use]
    pub fn stored(rows: impl IntoIterator<Item = Row>) -> Vec<Row> {
        let rows = rows.into_iter().filter(|row| key(&row.key).is_ok());
        let rows = rows.map(|row| Row {
            worth: match row.worth {
                Worth::Text(text) => Worth::Text(shortened(&text, LONGEST_VALUE).to_owned()),
                worth => worth,
            },
            ..row
        });
        rows.take(MOST_ROWS).collect()
    }
}

impl Intake {
    /// The same of what a trigger takes.
    #[must_use]
    pub fn stored(rows: impl IntoIterator<Item = Taken>) -> Vec<Taken> {
        let rows = rows.into_iter().filter(|row| key(&row.key).is_ok());
        rows.take(MOST_ROWS).collect()
    }

    /// The places in messages that it has something written in.
    pub(super) fn places(&self) -> impl Iterator<Item = &str> {
        let written = self.rows.iter().filter(|row| !row.is_variable);
        written.map(|row| row.place.as_str())
    }
}

fn picked() -> Picks {
    Picks {
        source: FurniSource::Picked,
        items: Vec::new(),
    }
}

/// The key somebody has typed, as it is kept if it can be one. Spaces in it are as good as lines below.
pub(super) fn key(typed: &str) -> Result<String, NameFault> {
    let spaced = typed.replace('_', " ");
    let key = spaced.trim_matches(|letter| letter <= ' ');
    let key = key.replace(' ', "_").to_lowercase();
    if key.is_empty() || length(&key) > LONGEST_KEY {
        return Err(NameFault::Length);
    }
    if !Insert::is_plain(&key) {
        return Err(NameFault::Syntax);
    }
    Ok(key)
}

/// Why something cannot go through a Link, or come out of one, the way somebody wants it to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkFault {
    /// Something other than Links was picked.
    NoLink,
    /// There is more of a message than goes through one.
    LongMessage,
    /// What was typed is no frame, or its numbers are none that go with one.
    Malformed,
    /// There is too much of it altogether.
    TooLarge,
    /// A row has a key that is none, or that of another.
    Key(NameFault),
    /// There is more of a text than a row takes.
    LongText,
    /// A row is to say what a variable is, and none was chosen.
    NoVariable,
    /// A row is to be written in what is no place in messages.
    Place(InsertFault),
    /// Two rows are to be the same.
    Conflict,
    /// A row is to be a variable that is none a stack can have of its own.
    Variable,
}

impl LinkFault {
    /// What whoever filled in the form is told: a key into the client's own texts.
    pub(super) const fn text(self) -> &'static str {
        match self {
            Self::NoLink => "wiredfurni.error.require_link_furni",
            Self::LongMessage => "wiredfurni.params.link.message_too_large",
            Self::Malformed => "wiredfurni.error.link.invalid_dataframe",
            Self::TooLarge => "wiredfurni.error.link.configuration_too_large",
            Self::Key(NameFault::Length) => "wiredfurni.error.link.key_length",
            Self::Key(fault) => fault.text(),
            Self::LongText => "wiredfurni.error.too_much_text",
            Self::NoVariable => "wiredfurni.params.link.select_source_variable",
            Self::Place(fault) => fault.text(),
            Self::Conflict => "wiredfurni.error.link.destination_conflict",
            Self::Variable => "wiredfurni.error.link.invalid_capture_variable",
        }
    }
}

/// As much of a text as so many bytes hold, without cutting a letter in half.
fn shortened(text: &str, most: usize) -> &str {
    if text.len() <= most {
        return text;
    }
    let mut ends = (0..=most).rev();
    let end = ends.find(|&end| text.is_char_boundary(end));
    text.get(..end.unwrap_or_default()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{NameFault, Parcel, key};

    #[test]
    fn spaces_in_a_key_are_as_good_as_lines_below() {
        assert_eq!(key(" _The best score_ "), Ok("the_best_score".to_owned()));
        assert_eq!(key("_ _"), Err(NameFault::Length));
        assert_eq!(key("però"), Err(NameFault::Syntax));
        assert_eq!(key(&"a".repeat(41)), Err(NameFault::Length));
    }

    #[test]
    fn a_letter_that_does_not_go_through_whole_does_not_go_through() {
        let text = format!("{}é", "a".repeat(999));
        let Parcel::Message(message) = Parcel::message(&text) else {
            unreachable!("a message is one");
        };
        assert_eq!(&*message, "a".repeat(999));
    }
}
