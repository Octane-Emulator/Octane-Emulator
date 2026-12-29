//! JSON with remarks in it, and commas behind the last of something, as the files of the client may be.

use std::path::Path;

use super::tree::{Fields, Tree};

/// Why something cannot be read as a file of the client.
#[derive(Debug, thiserror::Error)]
pub enum Unreadable {
    /// It is not JSON.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    /// A remark never ends.
    #[error("a remark never ends")]
    Endless,
    /// It is a value that has no fields.
    #[error("it has no fields")]
    Plain,
    /// Something in it is not what it should be.
    #[error("{0} is not what it should be")]
    Odd(&'static str),
    /// It is not there, or no text.
    #[error(transparent)]
    File(#[from] std::io::Error),
}

/// Whether the name of a file says that it is one.
#[must_use]
pub fn is_supported(path: &Path) -> bool {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_lowercase());
    let endings = [".json", ".jsonc"];
    name.is_some_and(|name| endings.iter().any(|&ending| name.ends_with(ending)))
}

/// Whether the emulator takes a sign for a gap between others.
pub(super) const fn is_gap(sign: char) -> bool {
    matches!(sign, '\t'..='\r' | '\u{1c}'..='\u{20}' | '\u{1680}' | '\u{2000}'..='\u{2006}'
        | '\u{2008}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{205f}' | '\u{3000}')
}

/// Reads one.
///
/// # Errors
///
/// When it is none.
pub fn read(text: &str) -> Result<Fields, Unreadable> {
    let text = without_last_commas(&without_remarks(text)?);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    match Tree::read(text)? {
        Tree::Fields(fields) => Ok(fields),
        _ => Err(Unreadable::Plain),
    }
}

/// Puts blanks in place of remarks, so that everything else is where it was.
///
/// # Errors
///
/// When one of them never ends.
pub fn without_remarks(text: &str) -> Result<String, Unreadable> {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(sign) = rest.chars().next() {
        let (part, is_kept) = match sign {
            '"' => (quoted(rest), true),
            '/' if rest.starts_with("//") => {
                let end = rest.find(['\r', '\n']).unwrap_or(rest.len());
                (rest.get(..end).unwrap_or(rest), false)
            }
            '/' if rest.starts_with("/*") => {
                let inside = rest.get(2..).unwrap_or_default();
                let end = inside.find("*/").ok_or(Unreadable::Endless)?;
                (rest.get(..end.saturating_add(4)).unwrap_or(rest), false)
            }
            _ => (rest.get(..sign.len_utf8()).unwrap_or(rest), true),
        };
        if is_kept {
            kept.push_str(part);
        } else {
            let blanks = part.bytes().map(|byte| match byte {
                b'\r' => '\r',
                b'\n' => '\n',
                _ => ' ',
            });
            kept.extend(blanks);
        }
        rest = rest.get(part.len()..).unwrap_or_default();
    }
    Ok(kept)
}

/// A text in quotes at the beginning of another, or all there is when it has no end.
fn quoted(text: &str) -> &str {
    let mut is_escaped = false;
    for (at, byte) in text.bytes().enumerate().skip(1) {
        match byte {
            _ if is_escaped => is_escaped = false,
            b'\\' => is_escaped = true,
            b'"' => return text.get(..=at).unwrap_or(text),
            _ => {}
        }
    }
    text
}

fn without_last_commas(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(sign) = rest.chars().next() {
        let part = match sign {
            '"' => quoted(rest),
            _ => rest.get(..sign.len_utf8()).unwrap_or(rest),
        };
        rest = rest.get(part.len()..).unwrap_or_default();
        let is_last = sign == ',' && rest.trim_start_matches(is_gap).starts_with(['}', ']']);
        if !is_last {
            kept.push_str(part);
        }
    }
    kept
}

#[cfg(test)]
#[expect(clippy::unwrap_used, reason = "these are tests")]
mod tests {
    use super::*;

    #[test]
    fn remarks_and_last_commas_are_passed_over() {
        let text =
            "\u{feff}{ // é\r\n \"a\": \"//,}\\\"/*\", /* two\nlines */ \"b\": [1, 2 , ] , }";
        assert_eq!(
            read(text).unwrap().to_string(),
            r#"{"a":"//,}\"/*","b":[1,2]}"#
        );
        assert_eq!(without_remarks(text).unwrap().len(), text.len());
        assert!(matches!(read("{} /* "), Err(Unreadable::Endless)));
        assert!(matches!(read("[1]"), Err(Unreadable::Plain)));
        assert!(read("{\"a\":1,,}").is_err());
    }
}
