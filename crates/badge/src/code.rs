//! Reading a badge code.

use std::str::FromStr;

use crate::Place;

/// How many characters a part is written with.
const PART: usize = 7;

/// How many parts a badge may have.
const MOST_PARTS: usize = 5;

/// Which of a hotel's elements a part is one of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    /// The shape at the back.
    Base,
    /// What is drawn on it.
    Symbol,
}

/// One part of a badge.
///
/// Written as a letter and six digits: three for the element, two for the colour, one for the place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Part {
    /// What `element` is the number of. `b` is a base, in either case, and any other letter a
    /// symbol.
    pub family: Family,
    /// The number of its element.
    pub element: u16,
    /// The number of its colour.
    pub colour: u16,
    /// Where it goes.
    pub place: Place,
}

/// What a badge is made of, from back to front: one to five parts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BadgeCode(Vec<Part>);

/// The text is not a badge code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a badge code is one to five parts, each a letter and six digits")]
pub struct NotABadge;

impl BadgeCode {
    /// Its parts, from back to front.
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.0
    }
}

impl FromStr for BadgeCode {
    type Err = NotABadge;

    fn from_str(code: &str) -> Result<Self, NotABadge> {
        let (parts, rest) = code.as_bytes().as_chunks::<PART>();
        if !rest.is_empty() || parts.is_empty() || parts.len() > MOST_PARTS {
            return Err(NotABadge);
        }
        let parts: Option<Vec<Part>> = parts.iter().copied().map(read).collect();
        parts.map(Self).ok_or(NotABadge)
    }
}

fn read([letter, element @ .., tens, ones, place]: [u8; PART]) -> Option<Part> {
    let family = match letter {
        b'b' | b'B' => Family::Base,
        _ if letter.is_ascii_alphabetic() => Family::Symbol,
        _ => return None,
    };
    Some(Part {
        family,
        element: number(&element)?,
        colour: number(&[tens, ones])?,
        place: Place::of(number(&[place])?),
    })
}

/// The number that up to three digits write, or `None` if they are not digits.
fn number(digits: &[u8]) -> Option<u16> {
    digits.iter().try_fold(0, |number, digit| {
        digit
            .is_ascii_digit()
            .then(|| number * 10 + u16::from(digit - b'0'))
    })
}
