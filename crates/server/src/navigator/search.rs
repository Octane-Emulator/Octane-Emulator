//! A text somebody types to find a room.
//!
//! The rules are written twice, as in the reference implementation: here for rooms that are at hand, and
//! in [`table`](super::table) for all there are. A test holds the two to each other.

use super::Listing;

/// What a text is looked for in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The owner, the name and the tags.
    Anything,
    /// The name.
    Name,
    /// The owner.
    Owner,
    /// The tags.
    Tag,
    /// The name of the group.
    Group,
    /// What the owner says of it.
    Description,
    /// What is on in it.
    Event,
}

const PREFIXES: [(&str, Field); 6] = [
    ("roomname:", Field::Name),
    ("owner:", Field::Owner),
    ("tag:", Field::Tag),
    ("group:", Field::Group),
    ("desc:", Field::Description),
    ("promo:", Field::Event),
];

/// A text, and what it is looked for in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Search {
    /// What it is looked for in.
    pub field: Field,
    /// The text. An empty one finds nothing.
    pub text: String,
}

impl Search {
    /// Reads what somebody has typed: `owner:ada` looks for one thing only, `ada` for a few.
    #[must_use]
    pub fn parse(typed: &str) -> Self {
        let text = trim(typed);
        let prefixed = PREFIXES.iter().find_map(|&(prefix, field)| {
            let (start, rest) = text.split_at_checked(prefix.len())?;
            start.eq_ignore_ascii_case(prefix).then_some((field, rest))
        });
        let (field, text) = prefixed.unwrap_or((Field::Anything, text));
        Self {
            field,
            text: trim(text).to_owned(),
        }
    }

    /// Whether it finds a room. An owner and a tag have to be the whole of it, a name has to have a word
    /// that begins so, and the rest may be anywhere.
    #[must_use]
    pub fn finds(&self, room: &Listing) -> bool {
        let text = &self.text;
        if text.is_empty() {
            return false;
        }
        let has_tag = || room.tags.iter().any(|tag| is_same(tag, text));
        match self.field {
            Field::Anything => {
                self.names_owner(room) || begins_a_word(&room.name, text) || has_tag()
            }
            Field::Name => begins_a_word(&room.name, text),
            Field::Owner => self.names_owner(room),
            Field::Tag => has_tag(),
            Field::Group => room
                .group
                .as_ref()
                .is_some_and(|group| begins_a_word(&group.name, text)),
            Field::Description => is_in(&room.description, text),
            Field::Event => room.event.as_ref().is_some_and(|event| {
                is_in(&format!("{} {}", event.title, event.description), text)
            }),
        }
    }

    /// Whether it is the name of the owner. Such rooms come first.
    #[must_use]
    pub fn names_owner(&self, room: &Listing) -> bool {
        matches!(self.field, Field::Anything | Field::Owner)
            && is_same(&room.owner_name, &self.text)
    }
}

/// Takes off what is not to be seen at both ends, and nothing else that is blank.
pub(super) fn trim(text: &str) -> &str {
    text.trim_matches(|c| c <= ' ')
}

/// Whether two texts are the same but for small and capital letters.
#[must_use]
pub fn is_same(one: &str, other: &str) -> bool {
    let is_same = |(a, b): (char, char)| {
        a == b || a.to_uppercase().eq(b.to_uppercase()) || a.to_lowercase().eq(b.to_lowercase())
    };
    one.chars().count() == other.chars().count() && one.chars().zip(other.chars()).all(is_same)
}

fn is_in(text: &str, part: &str) -> bool {
    text.to_lowercase().contains(&part.to_lowercase())
}

/// Whether a word in a text begins with this. Only plain letters and digits make a word go on.
fn begins_a_word(text: &str, start: &str) -> bool {
    let (text, start) = (text.to_lowercase(), start.to_lowercase());
    let mut before = None;
    text.char_indices().any(|(at, char)| {
        let is_start = !before.is_some_and(|c: char| c.is_ascii_alphanumeric());
        before = Some(char);
        is_start && text.get(at..).is_some_and(|rest| rest.starts_with(&start))
    })
}

#[cfg(test)]
mod tests {
    use super::{Field, Search, begins_a_word, is_same};

    #[test]
    fn a_prefix_says_what_to_look_in() {
        let read = |typed| {
            let search = Search::parse(typed);
            (search.field, search.text)
        };
        assert_eq!(read(" Owner: Ada "), (Field::Owner, "Ada".to_owned()));
        assert_eq!(read("tag:"), (Field::Tag, String::new()));
        assert_eq!(read("who:ada"), (Field::Anything, "who:ada".to_owned()));
        assert_eq!(read("ébé"), (Field::Anything, "ébé".to_owned()));
    }

    #[test]
    fn a_name_is_found_by_where_its_words_begin() {
        assert!(begins_a_word("Wired lab", "LAB"));
        assert!(begins_a_word("(lab)", "lab"));
        assert!(!begins_a_word("Collaboration", "lab"));
        assert!(!begins_a_word("lab", "labs"));
    }

    #[test]
    fn capitals_make_no_difference() {
        assert!(is_same("ÉCOLE", "école"));
        assert!(!is_same("a", "ab"));
    }
}
