//! Parsing of a badge code.
//!
//! A badge code is one to five parts of seven characters each. Every part is a letter followed by
//! six digits: `b` for a base or any other letter for a symbol, a three digit element id, a two
//! digit colour id and a one digit position. `b01015s02013` is a gold-ish base with a symbol on it.
//!
//! The reference implementation validates with the regex `(?:[A-Za-z]\d{6}){1,5}`. This module
//! accepts exactly that language, and no more: the parser below is a hand-written equivalent, so a
//! malformed code is rejected with a reason instead of a bare `false`.

use core::fmt;
use core::str::FromStr;

/// Badges are always drawn this many pixels square.
pub const BADGE_SIZE: u32 = 39;

/// A code may hold at most this many parts.
pub const MAX_PARTS: usize = 5;

/// Every part of a code is this many characters.
pub const PART_LEN: usize = 7;

/// Which family of elements a part draws from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PartKind {
    /// The badge's backing shape.
    Base,
    /// A symbol drawn over the base.
    Symbol,
}

impl PartKind {
    /// The letter this kind is written with in a canonical code.
    #[must_use]
    pub const fn letter(self) -> char {
        match self {
            Self::Base => 'b',
            Self::Symbol => 's',
        }
    }

    /// The kind a code's letter selects.
    ///
    /// Only `b`/`B` means a base; the reference implementation treats *every* other letter as a
    /// symbol, so `s0101`, `x0101` and `q0101` all name symbols. That is replicated here on
    /// purpose — see [`BadgeCode::is_canonical`].
    #[must_use]
    pub const fn from_letter(letter: u8) -> Self {
        if letter == b'b' || letter == b'B' {
            Self::Base
        } else {
            Self::Symbol
        }
    }
}

/// One part of a badge code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BadgePart {
    /// Base or symbol.
    pub kind: PartKind,
    /// The element id, `0..=999`.
    pub id: u16,
    /// The colour id, `0..=99`.
    pub colour_id: u8,
    /// The raw position digit, `0..=9`. Use [`BadgePart::anchor`] to place it.
    pub position: u8,
    /// The letter the code actually used, kept so a code round-trips byte for byte.
    letter: u8,
}

impl BadgePart {
    /// Where in the badge this part is drawn.
    #[must_use]
    pub const fn anchor(self) -> crate::Anchor {
        crate::Anchor::from_digit(self.position)
    }

    /// The letter this part was written with in the code it was parsed from.
    #[must_use]
    pub const fn letter(self) -> char {
        self.letter as char
    }

    /// True when the part's letter is the canonical one for its kind.
    #[must_use]
    pub const fn is_canonical(self) -> bool {
        self.letter == self.kind.letter() as u8
    }
}

/// A parsed badge code: one to five parts, in draw order.
///
/// Stored inline, so parsing a code allocates nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BadgeCode {
    parts: [BadgePart; MAX_PARTS],
    len: u8,
}

/// Why a string is not a badge code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BadgeCodeError {
    /// The string held no parts at all.
    #[error("a badge code needs at least one part, the code is empty")]
    Empty,
    /// The string was not a whole number of seven-character parts, or held more than five.
    #[error(
        "a badge code is 1 to {MAX_PARTS} parts of {PART_LEN} characters ({PART_LEN} to {max} in all), this code is {len}",
        max = MAX_PARTS * PART_LEN
    )]
    Length {
        /// How many characters the string had.
        len: usize,
    },
    /// A part did not start with an ASCII letter.
    #[error("part {index} of the code starts with {found:?}, a badge part starts with a letter")]
    NotALetter {
        /// Which part, counted from 1.
        index: usize,
        /// The character found in its place.
        found: char,
    },
    /// A part's six trailing characters were not all ASCII digits.
    #[error("part {index} of the code reads {part:?}, a badge part is a letter then six digits")]
    NotDigits {
        /// Which part, counted from 1.
        index: usize,
        /// The part as written.
        part: String,
    },
}

impl BadgeCode {
    /// The code's parts, in the order they are drawn.
    #[must_use]
    pub fn parts(&self) -> &[BadgePart] {
        &self.parts[..self.len as usize]
    }

    /// How many parts the code holds, `1..=5`.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len as usize
    }

    /// Always false: a parsed code holds at least one part. Present so clippy stays quiet.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// True when every part uses the canonical letter for its kind, so [`fmt::Display`] gives back
    /// exactly the string this was parsed from.
    #[must_use]
    pub fn is_canonical(&self) -> bool {
        self.parts().iter().all(|part| part.is_canonical())
    }

    /// The code written with canonical `b`/`s` letters.
    ///
    /// Two codes that draw the same badge share one canonical form, which makes it a good cache key
    /// and a good file name.
    #[must_use]
    pub fn to_canonical_string(&self) -> String {
        let mut out = String::with_capacity(self.len() * PART_LEN);
        for part in self.parts() {
            use fmt::Write as _;
            let _ = write!(
                out,
                "{}{:03}{:02}{}",
                part.kind.letter(),
                part.id,
                part.colour_id,
                part.position
            );
        }
        out
    }
}

impl FromStr for BadgeCode {
    type Err = BadgeCodeError;

    fn from_str(code: &str) -> Result<Self, Self::Err> {
        if code.is_empty() {
            return Err(BadgeCodeError::Empty);
        }
        // Work on bytes: every valid code is ASCII, so a multi-byte character can only ever be a
        // rejection, and slicing by index below can never split a character.
        let bytes = code.as_bytes();
        if !bytes.len().is_multiple_of(PART_LEN) || bytes.len() > MAX_PARTS * PART_LEN {
            return Err(BadgeCodeError::Length { len: code.len() });
        }

        let mut parts = [BadgePart {
            kind: PartKind::Base,
            id: 0,
            colour_id: 0,
            position: 0,
            letter: b'b',
        }; MAX_PARTS];
        let mut len = 0u8;

        for (index, chunk) in bytes.chunks_exact(PART_LEN).enumerate() {
            let human = index + 1;
            let letter = chunk[0];
            if !letter.is_ascii_alphabetic() {
                return Err(BadgeCodeError::NotALetter {
                    index: human,
                    // The code may not be ASCII at all, so report the real character.
                    found: code[index * PART_LEN..].chars().next().unwrap_or('\u{fffd}'),
                });
            }
            let digits = &chunk[1..];
            if !digits.iter().all(u8::is_ascii_digit) {
                return Err(BadgeCodeError::NotDigits {
                    index: human,
                    part: String::from_utf8_lossy(chunk).into_owned(),
                });
            }

            let num = |slice: &[u8]| -> u16 {
                slice
                    .iter()
                    .fold(0u16, |acc, byte| acc * 10 + u16::from(byte - b'0'))
            };

            parts[index] = BadgePart {
                kind: PartKind::from_letter(letter),
                id: num(&digits[0..3]),
                // Two digits, so at most 99: the cast cannot truncate.
                colour_id: num(&digits[3..5]) as u8,
                position: digits[5] - b'0',
                letter,
            };
            len += 1;
        }

        Ok(Self { parts, len })
    }
}

impl fmt::Display for BadgeCode {
    /// Writes the code back exactly as it was parsed, letters included.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for part in self.parts() {
            write!(
                f,
                "{}{:03}{:02}{}",
                part.letter(),
                part.id,
                part.colour_id,
                part.position
            )?;
        }
        Ok(())
    }
}
