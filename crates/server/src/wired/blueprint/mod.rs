//! What a [blueprint](Blueprint) looks like that people pass on: a code.
//!
//! It is `OWS1:` and then a `document`, which is JSON, compressed as gzip does and written in base64. Codes are the
//! emulator's, so that one of a hotel that runs it can be built here, and the other way round. Anybody can make one up, and
//! nothing in it is taken for true: it says what somebody would like to have, and the room what comes of that.

mod document;
mod report;

pub use report::{refusal, report};

use std::io::{Read as _, Write as _};

use base64::Engine as _;
use base64::alphabet::STANDARD as LETTERS;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig, STANDARD};
use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use polaris_game::furniture::wired::Blueprint;

use document::Document;

/// What a code begins with, whose number is that of the way it is written.
const MARK: &str = "OWS1:";

/// How long a code can be, in the client's units: it is one text in a packet.
const LONGEST: usize = 65_000;

/// How much there can be in one, so that a small code does not become something huge.
const MOST: u64 = 2 * 1024 * 1024;

/// Reads base64 as leniently as those who write mails do: with whatever stands in between left out, and with or without what
/// fills it up at the end.
const LENIENT: GeneralPurpose = GeneralPurpose::new(
    &LETTERS,
    GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

/// What has become of a code as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// It is there, or was read.
    Done,
    /// Whoever wants one may not set the boxes of the room.
    NotAllowed,
    /// There are no boxes in the room.
    Nothing,
    /// It is longer than there is room for.
    TooLong,
    /// There are more boxes than a blueprint can have on it.
    TooMany,
    /// It is no code.
    Unreadable,
    /// It is one of a way of writing them that nobody knows here.
    Unknown,
}

impl Status {
    /// The client's number for it.
    #[must_use]
    pub const fn number(self) -> i32 {
        match self {
            Self::Done => 0,
            Self::NotAllowed => 1,
            Self::Nothing => 2,
            Self::TooLong => 3,
            Self::TooMany => 4,
            Self::Unreadable => 5,
            Self::Unknown => 6,
        }
    }
}

/// The code of a blueprint.
///
/// # Errors
///
/// [`Status::TooLong`] when there is no room for all of it in one.
pub fn write(blueprint: &Blueprint) -> Result<String, Status> {
    let mut packed = GzEncoder::new(Vec::new(), Compression::default());
    let packed = packed
        .write_all(Document::of(blueprint).written().as_bytes())
        .and_then(|()| packed.finish());
    let packed = packed.map_err(|_| Status::TooLong)?;
    let mut code = MARK.to_owned();
    STANDARD.encode_string(packed, &mut code);
    if code.len() > LONGEST {
        return Err(Status::TooLong);
    }
    Ok(code)
}

/// The blueprint in a code that somebody has sent.
///
/// # Errors
///
/// Why it is none that can be read.
pub fn read(code: &str) -> Result<Blueprint, Status> {
    let code = code.trim();
    if code.encode_utf16().count() > LONGEST {
        return Err(Status::TooLong);
    }
    let packed = code.strip_prefix(MARK).ok_or(Status::Unreadable)?;
    let packed = unarmoured(packed).ok_or(Status::Unreadable)?;
    let mut text = Vec::new();
    // One byte more than there may be says that there are too many.
    let mut unpacked = GzDecoder::new(&*packed).take(MOST + 1);
    let read = unpacked.read_to_end(&mut text);
    if u64::try_from(text.len()).is_ok_and(|length| length > MOST) {
        return Err(Status::TooLong);
    }
    read.map_err(|_| Status::Unreadable)?;
    let text = String::from_utf8_lossy(&text);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    Ok(Document::read(text)?.drawn())
}

/// The bytes that some base64 stands for.
fn unarmoured(text: &str) -> Option<Vec<u8>> {
    let is_letter = |sign: &u8| sign.is_ascii_alphanumeric() || matches!(sign, b'+' | b'/');
    let mut signs = text.bytes();
    let letters: Vec<u8> = signs
        .by_ref()
        .take_while(|sign| *sign != b'=')
        .filter(is_letter)
        .collect();
    // Nothing comes after what fills it up.
    if signs.any(|sign| is_letter(&sign)) {
        return None;
    }
    LENIENT.decode(letters).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
