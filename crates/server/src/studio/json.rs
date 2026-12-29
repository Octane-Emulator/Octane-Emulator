//! JSON as the emulator writes it, down to what it writes in another way than others.

use std::io;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::ser::{Formatter, Serializer};

use super::Problem;

/// Writes what could be read as HTML by its number.
struct Careful;

impl Formatter for Careful {
    fn write_string_fragment<W: ?Sized + io::Write>(
        &mut self,
        to: &mut W,
        text: &str,
    ) -> io::Result<()> {
        let mut rest = text;
        while let Some((at, sign)) = rest.char_indices().find(|&(_, sign)| is_odd(sign)) {
            let (front, back) = rest.split_at_checked(at).unwrap_or((rest, ""));
            to.write_all(front.as_bytes())?;
            write!(to, "\\u{:04x}", u32::from(sign))?;
            rest = back.get(sign.len_utf8()..).unwrap_or_default();
        }
        to.write_all(rest.as_bytes())
    }
}

const fn is_odd(sign: char) -> bool {
    matches!(sign, '<' | '>' | '&' | '=' | '\'' | '\u{2028}' | '\u{2029}')
}

/// Writes something down.
pub(super) fn written<T: Serialize + ?Sized>(what: &T) -> String {
    let mut text = Vec::new();
    let mut to = Serializer::with_formatter(&mut text, Careful);
    if let Err(error) = what.serialize(&mut to) {
        // Everything that is written has names for its fields and goes into memory.
        tracing::error!(%error, "something could not be written as JSON");
    }
    String::from_utf8(text).unwrap_or_default()
}

/// Reads something back.
pub(super) fn read<T: DeserializeOwned>(text: &str) -> Result<T, Problem> {
    serde_json::from_str(text).map_err(|error| Problem::refused(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_could_be_html_is_written_by_its_number() {
        assert_eq!(
            written("<a href='x'>&\u{2028}\u{1}\"é\n"),
            "\"\\u003ca href\\u003d\\u0027x\\u0027\\u003e\\u0026\\u2028\\u0001\\\"é\\n\""
        );
    }
}
