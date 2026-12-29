//! What boxes are set to that get people further with what the whole hotel counts: with something they achieve, or on a
//! reward track.
//!
//! What they do reaches further than the room, so the hotel has a say in it: which achievements and tracks wired may do
//! something with, and how much of it anybody gets in a while.

use super::letters::{cut, length};
use super::source::UserSource;
use super::variable::Operand;

/// Something that gets people further, or sets them back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// They are one step further with an achievement, whether the hotel lets wired do so or not: nobody may set such a box
    /// who may not have boxes give people things.
    Achieve {
        /// What it is called.
        name: String,
        /// Who.
        users: UserSource,
    },
    /// They are so much further with one that an extra of the room names, or get as far.
    Advance {
        /// What it is called.
        name: String,
        /// Whether they get that far, and not so much further.
        is_raised: bool,
        /// How much.
        amount: Operand,
        /// Who.
        users: UserSource,
    },
    /// They have done a task of a reward track so many times more, or so many times.
    Track {
        /// The track.
        track: String,
        /// The task.
        task: String,
        /// Whether that is added to what they have done.
        is_added: bool,
        /// How many times.
        amount: Operand,
        /// Who.
        users: UserSource,
    },
    /// They have not done anything for a track.
    Reset {
        /// The track.
        track: String,
        /// Who.
        users: UserSource,
    },
}

/// The sorts of that.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProgressKind {
    /// One step with an achievement.
    Achieve,
    /// So much further with one, or as far.
    Advance,
    /// So much of a task of a track.
    Track,
    /// Nothing of a track.
    Reset,
}

/// How long what an extra names may be, in the client's units.
const LONGEST_LIST: usize = 2_000;

/// How many achievements it can name.
const MOST_NAMES: usize = 50;

/// How long the name of one may be.
const LONGEST_NAME: usize = 64;

/// How long the name of a track or of a task may be on a form, and how long it was before.
const LONGEST_ID: usize = 100;
const LONGEST_OLD_ID: usize = 64;

/// The most of a task that is done at once.
const MOST_DONE: i32 = 1_000_000;

fn trimmed(text: &str) -> &str {
    text.trim_matches(|character| character <= ' ')
}

/// Whether something can be what an achievement is called.
fn is_a_name(name: &str) -> bool {
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-';
    (1..=LONGEST_NAME).contains(&name.len()) && name.bytes().all(is_plain)
}

impl Progress {
    /// The achievements that are named in a text, each once. What is none is left out, and so is what is too much.
    #[must_use]
    pub fn names(typed: &str) -> Vec<String> {
        let typed = cut(typed, LONGEST_LIST);
        let is_between = |character: char| {
            matches!(
                character,
                ',' | ';' | ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'
            )
        };
        Self::listed(typed.split(is_between))
    }

    /// The same of names that stand by themselves.
    #[must_use]
    pub fn listed<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
        let mut listed: Vec<String> = Vec::new();
        for name in names {
            if listed.len() >= MOST_NAMES {
                break;
            }
            if is_a_name(name) && !listed.iter().any(|other| other == name) {
                listed.push(name.to_owned());
            }
        }
        listed
    }

    /// The one achievement that is named in a text, if it is one.
    #[must_use]
    pub fn name(typed: &str) -> Option<String> {
        let mut names = Self::names(trimmed(typed)).into_iter();
        names.next().filter(|_| names.next().is_none())
    }

    /// The track or the task that is named in a text, if it can be one. What staff call them can have more in it than what
    /// the client lets one type, and is not as long.
    #[must_use]
    pub fn id(typed: &str) -> Option<String> {
        let id = trimmed(typed);
        let is_plain = |character: char| character.is_ascii_alphanumeric() || character == '_';
        let is_new = length(id) <= LONGEST_ID && id.chars().all(is_plain);
        let is_known = |character: char| {
            let is_letter = character.len_utf16() == 1 && character.is_alphanumeric();
            is_letter || matches!(character, '_' | '-' | '.')
        };
        let is_old = length(id) <= LONGEST_OLD_ID && id.chars().all(is_known);
        (!id.is_empty() && (is_new || is_old)).then(|| id.to_owned())
    }

    /// The track that is to be begun anew, as it is typed on the form for that: anything on one line, and also nothing.
    pub(super) fn reset_id(typed: &str) -> Option<String> {
        let is_one = length(typed) <= LONGEST_ID && !typed.contains('\t');
        is_one.then(|| typed.to_owned())
    }

    /// The same as it was written down.
    #[must_use]
    pub fn stored_reset_id(stored: &str) -> String {
        let id = Self::reset_id(stored).filter(|id| !id.is_empty());
        id.or_else(|| Self::id(stored)).unwrap_or_default()
    }

    /// How many times a task can be done at once that are nearest to this.
    #[must_use]
    pub fn times(number: i32) -> i32 {
        number.clamp(1, MOST_DONE)
    }

    pub(super) fn fresh(kind: ProgressKind) -> Self {
        let users = UserSource::Trigger;
        let once = |amount: Operand| Operand {
            number: 1,
            ..amount
        };
        match kind {
            ProgressKind::Achieve => Self::Achieve {
                name: String::new(),
                users,
            },
            ProgressKind::Advance => {
                let mut amount = once(Operand::default());
                amount.what.holder = super::variable::Holder::Furni;
                Self::Advance {
                    name: String::new(),
                    is_raised: false,
                    amount,
                    users,
                }
            }
            ProgressKind::Track => Self::Track {
                track: String::new(),
                task: String::new(),
                is_added: false,
                amount: once(Operand::fresh()),
                users,
            },
            ProgressKind::Reset => Self::Reset {
                track: String::new(),
                users,
            },
        }
    }

    pub(super) const fn kind(&self) -> ProgressKind {
        match self {
            Self::Achieve { .. } => ProgressKind::Achieve,
            Self::Advance { .. } => ProgressKind::Advance,
            Self::Track { .. } => ProgressKind::Track,
            Self::Reset { .. } => ProgressKind::Reset,
        }
    }

    /// Whether it does nothing if nobody has set the trigger off.
    pub(super) fn needs_somebody(&self) -> bool {
        match self {
            Self::Advance { amount, users, .. } => {
                let goes_by_theirs = amount.is_variable && amount.what.needs_somebody();
                matches!(users, UserSource::Trigger) || goes_by_theirs
            }
            Self::Achieve { users, .. } | Self::Track { users, .. } | Self::Reset { users, .. } => {
                matches!(users, UserSource::Trigger)
            }
        }
    }

    /// Whether clients are told what it gets people further with.
    pub(crate) const fn is_told_of(&self) -> bool {
        matches!(self, Self::Achieve { .. })
    }

    /// The achievement that they are told of, whatever that is.
    pub(crate) fn given_name(&self) -> Option<&str> {
        match self {
            Self::Achieve { name, .. } if !name.trim().is_empty() => Some(name),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Progress;

    #[test]
    fn achievements_are_named_one_after_the_other() {
        let names = Progress::names("Login, Tag;Login\nno!body  ACH_X-1");
        assert_eq!(names, ["Login", "Tag", "ACH_X-1"]);
        let many: Vec<String> = (0..60).map(|number| format!("N{number}")).collect();
        assert_eq!(Progress::names(&many.join(" ")).len(), 50);
        assert_eq!(Progress::names(&"x".repeat(65)), Vec::<String>::new());
    }

    #[test]
    fn one_achievement_is_one_name() {
        let name = |typed| Progress::name(typed);
        assert_eq!(name(" Login ;"), Some("Login".to_owned()));
        assert_eq!(name("Login Tag"), None);
        assert_eq!(name("ok bad!"), Some("ok".to_owned()));
        assert_eq!(name(""), None);
    }

    #[test]
    fn a_track_can_be_called_what_staff_call_it() {
        let id = |typed: &str| Progress::id(typed).unwrap_or_default();
        assert_eq!(id(" season_1 "), "season_1");
        assert_eq!(id("è-1.b"), "è-1.b");
        assert_eq!(id(&"x".repeat(100)).len(), 100);
        assert_eq!(id(&format!("{}-", "x".repeat(64))), "");
        for wrong in ["", " ", "a b", "a:b", "😀"] {
            assert_eq!(id(wrong), "", "{wrong}");
        }
    }

    #[test]
    fn a_track_that_begins_anew_can_be_none() {
        assert_eq!(Progress::reset_id(""), Some(String::new()));
        assert_eq!(Progress::reset_id(" a b "), Some(" a b ".to_owned()));
        assert_eq!(Progress::reset_id("a\tb"), None);
        assert_eq!(Progress::stored_reset_id(&"x".repeat(101)), "");
        assert_eq!(Progress::stored_reset_id("a\t"), "a");
    }
}
