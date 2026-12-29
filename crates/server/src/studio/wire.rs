//! Long texts as they go over the line: packed, written with letters, and cut into pieces.

use std::io::{Read as _, Write as _};

use base64::Engine as _;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use flate2::Compression;
use flate2::read::MultiGzDecoder;
use flate2::write::GzEncoder;

/// The most signs in a piece.
const LONGEST_PIECE: usize = 32_767;

/// The most pieces of a document.
pub const MOST_PIECES: usize = 256;

/// The most bytes of a document once it is unpacked.
const MOST_BYTES: usize = 32 * 1024 * 1024;

/// Reads what others write, with or without what they fill it up with.
const LETTERS: GeneralPurpose = GeneralPurpose::new(
    &alphabet::STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::Indifferent)
        .with_decode_allow_trailing_bits(true),
);

/// Packs a text. Nothing stays nothing.
pub(super) fn packed(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut packed = GzEncoder::new(Vec::new(), Compression::default());
    // It goes into memory, which takes it.
    let written = packed
        .write_all(text.as_bytes())
        .and_then(|()| packed.finish());
    let letters = LETTERS.encode(written.unwrap_or_default());
    let pieces = letters.as_bytes().chunks(LONGEST_PIECE);
    pieces
        .map(|piece| String::from_utf8_lossy(piece).into_owned())
        .collect()
}

/// The same for a document, unless it is too long for that.
pub(super) fn packed_document(text: &str) -> Option<Vec<String>> {
    let pieces = (text.len() <= MOST_BYTES).then(|| packed(text))?;
    (pieces.len() <= MOST_PIECES).then_some(pieces)
}

/// Unpacks a document.
#[must_use]
pub fn unpacked(pieces: &[String]) -> Option<String> {
    let is_short = |piece: &String| piece.encode_utf16().count() <= LONGEST_PIECE;
    if pieces.len() > MOST_PIECES || !pieces.iter().all(is_short) {
        return None;
    }
    if pieces.is_empty() {
        return Some(String::new());
    }
    let packed = LETTERS.decode(pieces.concat()).ok()?;
    let mut text = Vec::new();
    let most = u64::try_from(MOST_BYTES).unwrap_or(u64::MAX);
    let mut unpacked = MultiGzDecoder::new(packed.as_slice()).take(most.saturating_add(1));
    unpacked.read_to_end(&mut text).ok()?;
    (text.len() <= MOST_BYTES).then(|| String::from_utf8_lossy(&text).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_comes_back_as_it_was() {
        let text = "é😀 'x'\n".repeat(9_000);
        assert_eq!(unpacked(&packed(&text)), Some(text));
        assert_eq!(unpacked(&[]).as_deref(), Some(""));
        assert_eq!(unpacked(&["no".to_owned()]), None);
        assert_eq!(unpacked(&["x".repeat(LONGEST_PIECE + 1)]), None);
    }
}
