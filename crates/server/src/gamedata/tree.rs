//! What is written in a file of the client, in the order it is written in, and with its numbers as they stand
//! there. The emulator hands both on as they were.

use std::fmt::{self, Formatter, Write as _};

use serde::Deserialize;
use serde::de::{Deserializer, Error as _, MapAccess, Visitor};
use serde_json::value::RawValue;

/// How far a power of ten may go in a number that is read as a whole one.
const FARTHEST: i64 = 10_000;

/// A value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tree {
    /// Nothing.
    Nothing,
    /// Yes or no.
    Flag(bool),
    /// A number, as it is written.
    Number(String),
    /// A text.
    Text(String),
    /// Several, one after the other.
    List(Vec<Self>),
    /// Several, each with a name.
    Fields(Fields),
}

/// Values with names, in the order in which the names were first there. The last value of each counts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fields(Vec<(String, Tree)>);

/// The same before anybody has looked into what they are.
struct Unread<'a>(Vec<(String, &'a RawValue)>);

impl<'de: 'a, 'a> Deserialize<'de> for Unread<'a> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Each;

        impl<'de> Visitor<'de> for Each {
            type Value = Vec<(String, &'de RawValue)>;

            fn expecting(&self, to: &mut Formatter<'_>) -> fmt::Result {
                to.write_str("values with names")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut all: A) -> Result<Self::Value, A::Error> {
                let mut fields = Vec::new();
                while let Some(field) = all.next_entry()? {
                    fields.push(field);
                }
                Ok(fields)
            }
        }

        from.deserialize_map(Each).map(Unread)
    }
}

impl Tree {
    /// Reads one.
    ///
    /// # Errors
    ///
    /// When it is not JSON as it is meant to be written.
    pub fn read(text: &str) -> Result<Self, serde_json::Error> {
        let text = text.trim_matches([' ', '\t', '\r', '\n']);
        Ok(match text.bytes().next() {
            Some(b'{') => {
                let Unread(unread) = serde_json::from_str(text)?;
                let mut fields = Fields::default();
                for (name, value) in unread {
                    fields.put(name, Self::read(value.get())?);
                }
                Self::Fields(fields)
            }
            Some(b'[') => {
                let unread: Vec<&RawValue> = serde_json::from_str(text)?;
                let all: Result<_, _> =
                    unread.iter().map(|value| Self::read(value.get())).collect();
                Self::List(all?)
            }
            Some(b'"') => Self::Text(serde_json::from_str(text)?),
            Some(b't' | b'f') => Self::Flag(serde_json::from_str(text)?),
            Some(b'n') => serde_json::from_str::<()>(text).map(|()| Self::Nothing)?,
            Some(_) => Self::Number(serde_json::from_str::<&RawValue>(text)?.get().to_owned()),
            None => return Err(serde_json::Error::custom("there is nothing")),
        })
    }

    /// The fields in it, if it has any.
    #[must_use]
    pub const fn fields(&self) -> Option<&Fields> {
        match self {
            Self::Fields(fields) => Some(fields),
            _ => None,
        }
    }

    /// What is in it, if it is a list.
    #[must_use]
    pub fn list(&self) -> Option<&[Self]> {
        match self {
            Self::List(all) => Some(all),
            _ => None,
        }
    }

    /// Whether it is neither nothing nor made of others.
    #[must_use]
    pub const fn is_plain(&self) -> bool {
        matches!(self, Self::Flag(_) | Self::Number(_) | Self::Text(_))
    }

    /// It as a text. A list of one thing is that thing.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        match self {
            Self::Flag(flag) => Some(flag.to_string()),
            Self::Number(text) | Self::Text(text) => Some(text.clone()),
            Self::List(all) => match all.as_slice() {
                [one] => one.text(),
                _ => None,
            },
            Self::Nothing | Self::Fields(_) => None,
        }
    }

    /// It as a whole number, of which what is behind the point is left off. A list of one thing is that thing.
    #[must_use]
    pub fn whole(&self) -> Option<i32> {
        match self {
            Self::Number(text) => text.parse().ok().or_else(|| lowest_bits(text)),
            Self::Text(text) => text.parse().ok(),
            Self::List(all) => match all.as_slice() {
                [one] => one.whole(),
                _ => None,
            },
            Self::Nothing | Self::Flag(_) | Self::Fields(_) => None,
        }
    }

    /// It as a number.
    #[must_use]
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(text) => text.parse().ok(),
            Self::Text(text) => {
                let text = text.trim_matches(|sign| sign <= ' ');
                // The emulator takes a letter behind it that says how exact it is.
                let ends_in = |sign: char| sign.is_ascii_digit() || sign == '.';
                let plain = text.strip_suffix(['d', 'D', 'f', 'F']);
                plain
                    .filter(|text| text.ends_with(ends_in))
                    .unwrap_or(text)
                    .parse()
                    .ok()
            }
            _ => None,
        }
    }
}

/// What is left of a number for which there are not enough bits.
fn lowest_bits(text: &str) -> Option<i32> {
    let (is_negative, text) = text
        .strip_prefix('-')
        .map_or((false, text), |text| (true, text));
    let (digits, power) = match text.split_once(['e', 'E']) {
        Some((digits, power)) => (digits, power.parse::<i64>().ok()?),
        None => (text, 0),
    };
    if power.abs() >= FARTHEST {
        return None;
    }
    let (front, back) = digits.split_once('.').unwrap_or((digits, ""));
    let count = i64::try_from(front.len()).ok()?.checked_add(power)?;
    let zeros = std::iter::repeat('0');
    let digits = front.chars().chain(back.chars()).chain(zeros);
    let kept = digits.take(usize::try_from(count).unwrap_or(0));
    let number = kept
        .filter_map(|digit| digit.to_digit(10))
        .fold(0_u32, |number, digit| {
            number.wrapping_mul(10).wrapping_add(digit)
        });
    let number = number.cast_signed();
    Some(if is_negative {
        number.wrapping_neg()
    } else {
        number
    })
}

impl Fields {
    fn put(&mut self, name: String, value: Tree) {
        match self.0.iter_mut().find(|(known, _)| *known == name) {
            Some((_, known)) => *known = value,
            None => self.0.push((name, value)),
        }
    }

    /// The one with this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Tree> {
        self.0
            .iter()
            .find(|(known, _)| known == name)
            .map(|(_, value)| value)
    }

    /// All of them.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Tree)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }
}

impl fmt::Display for Fields {
    fn fmt(&self, to: &mut Formatter<'_>) -> fmt::Result {
        to.write_char('{')?;
        for (at, (name, value)) in self.0.iter().enumerate() {
            if at > 0 {
                to.write_char(',')?;
            }
            quote(name, to)?;
            write!(to, ":{value}")?;
        }
        to.write_char('}')
    }
}

/// As the emulator writes it again.
impl fmt::Display for Tree {
    fn fmt(&self, to: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nothing => to.write_str("null"),
            Self::Flag(flag) => write!(to, "{flag}"),
            Self::Number(text) => to.write_str(text),
            Self::Text(text) => quote(text, to),
            Self::List(all) => {
                to.write_char('[')?;
                for (at, value) in all.iter().enumerate() {
                    if at > 0 {
                        to.write_char(',')?;
                    }
                    write!(to, "{value}")?;
                }
                to.write_char(']')
            }
            Self::Fields(fields) => write!(to, "{fields}"),
        }
    }
}

/// Writes a text as it is in JSON.
pub(super) fn quote(text: &str, to: &mut impl fmt::Write) -> fmt::Result {
    to.write_char('"')?;
    for sign in text.chars() {
        match sign {
            '"' => to.write_str("\\\"")?,
            '\\' => to.write_str("\\\\")?,
            '\t' => to.write_str("\\t")?,
            '\u{8}' => to.write_str("\\b")?,
            '\n' => to.write_str("\\n")?,
            '\r' => to.write_str("\\r")?,
            '\u{c}' => to.write_str("\\f")?,
            '\0'..='\u{1f}' | '\u{2028}' | '\u{2029}' => write!(to, "\\u{:04x}", u32::from(sign))?,
            _ => to.write_char(sign)?,
        }
    }
    to.write_char('"')
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "these are tests")]
mod tests {
    use super::*;

    #[test]
    fn what_is_read_is_written_as_it_stood_there() {
        let text = r#" { "b" : 1.50 , "a":[ true,null,"\u00e9\n\/"], "b":1e3, "c":{} } "#;
        let tree = Tree::read(text).unwrap();
        assert_eq!(
            tree.to_string(),
            r#"{"b":1e3,"a":[true,null,"é\n/"],"c":{}}"#
        );
        for odd in ["", "{", "{a:1}", "[1,]", "tru", "'a'", "01", "{} {}"] {
            assert!(Tree::read(odd).is_err(), "{odd}");
        }
    }

    #[test]
    fn a_number_becomes_a_whole_one() {
        let whole = |text: &str| Tree::read(text).unwrap().whole();
        assert_eq!(whole("-7"), Some(-7));
        assert_eq!(whole("1.9"), Some(1));
        assert_eq!(whole("-1.25e2"), Some(-125));
        assert_eq!(whole("12e-1"), Some(1));
        assert_eq!(whole("4294967297"), Some(1));
        assert_eq!(whole("1e9999"), Some(0));
        assert_eq!(whole("1e10000"), None);
        assert_eq!(whole("\"12\""), Some(12));
        assert_eq!(whole("\"1.5\""), None);
        assert_eq!(whole("[3]"), Some(3));
        assert_eq!(whole("true"), None);
    }
}
