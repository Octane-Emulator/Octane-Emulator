//! Says which statements the database took long over.
//!
//! What is written down is the statement without anything in it that could be about somebody: the values are apart from it
//! to begin with, and those that are written in it are left out.

use std::fmt::Write as _;
use std::time::Duration;

use sha2::{Digest as _, Sha256};

/// Of what is written down of a statement to tell it by, this much is looked at.
const WHOLE: usize = 8192;

/// When a statement is slow, and how much of it is written down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slowness {
    /// How long it takes at least.
    pub from: Duration,
    /// How long the text may be.
    pub longest: usize,
}

impl Default for Slowness {
    fn default() -> Self {
        Self {
            from: Duration::from_millis(250),
            longest: 1024,
        }
    }
}

/// A statement on one line, without comments and with a question mark for every value in it.
#[must_use]
pub fn bare(statement: &str, longest: usize) -> String {
    let signs: Vec<char> = statement.chars().collect();
    if signs.iter().all(|&sign| is_blank(sign)) {
        return "<unknown>".to_owned();
    }
    let mut out: Vec<char> = Vec::new();
    let mut is_apart = false;
    let mut at = 0;
    while let Some(&sign) = signs.get(at) {
        if out.len() >= longest.saturating_add(64) {
            break;
        }
        let next = signs.get(at.saturating_add(1)).copied();
        let skips_to = match (sign, next) {
            (sign, _) if is_blank(sign) => Some(at.saturating_add(1)),
            ('#', _) => Some(end_of_line(&signs, at.saturating_add(1))),
            ('-', Some('-')) => Some(end_of_line(&signs, at.saturating_add(2))),
            ('/', Some('*')) => Some(end_of_comment(&signs, at.saturating_add(2))),
            _ => None,
        };
        if let Some(to) = skips_to {
            is_apart = !out.is_empty();
            at = to;
            continue;
        }
        if std::mem::take(&mut is_apart) {
            out.push(' ');
        }
        match sign {
            '\'' | '"' => {
                out.push('?');
                at = end_of_text(&signs, at.saturating_add(1), sign);
            }
            '`' => at = copy_name(&signs, at, &mut out),
            sign => {
                out.push(sign);
                at = at.saturating_add(1);
            }
        }
    }
    while out.pop_if(|sign| is_blank(*sign)).is_some() {}
    let text = without_numbers(&out);
    if text.chars().count() <= longest {
        return text;
    }
    let cut: String = text.chars().take(longest.saturating_sub(3)).collect();
    format!("{}...", cut.trim_end_matches(is_blank))
}

/// What a statement is told by, whatever values are in it.
#[must_use]
pub fn fingerprint(statement: &str) -> String {
    let hash = Sha256::digest(bare(statement, WHOLE).as_bytes());
    let half = hash.iter().take(8);
    half.fold(String::with_capacity(16), |mut told, byte| {
        // Nothing keeps a text from getting longer.
        let _ = write!(told, "{byte:02x}");
        told
    })
}

fn is_blank(sign: char) -> bool {
    sign.is_whitespace() && !matches!(sign, '\u{a0}' | '\u{2007}' | '\u{202f}' | '\u{85}')
        || matches!(sign, '\u{1c}'..='\u{1f}')
}

fn end_of_line(signs: &[char], from: usize) -> usize {
    let left = signs.iter().skip(from);
    from.saturating_add(left.take_while(|sign| !matches!(sign, '\n' | '\r')).count())
}

fn end_of_comment(signs: &[char], from: usize) -> usize {
    let rest = signs.get(from..).unwrap_or_default();
    let end = rest.windows(2).position(|two| two == ['*', '/']);
    end.map_or(signs.len(), |end| {
        from.saturating_add(end).saturating_add(2)
    })
}

/// Where a text ends that is between these. One of them twice is one in the text.
fn end_of_text(signs: &[char], from: usize, quote: char) -> usize {
    let mut at = from;
    while let Some(&sign) = signs.get(at) {
        at = at.saturating_add(1);
        if sign == '\\' && at < signs.len() {
            at = at.saturating_add(1);
        } else if sign == quote {
            if signs.get(at) != Some(&quote) {
                return at;
            }
            at = at.saturating_add(1);
        }
    }
    at
}

/// Copies the name of a table or a column, in which there may be anything.
fn copy_name(signs: &[char], from: usize, out: &mut Vec<char>) -> usize {
    let mut at = from.saturating_add(1);
    out.push('`');
    while let Some(&sign) = signs.get(at) {
        at = at.saturating_add(1);
        out.push(sign);
        if sign == '`' {
            if signs.get(at) != Some(&'`') {
                break;
            }
            out.push('`');
            at = at.saturating_add(1);
        }
    }
    at
}

const fn is_of_word(sign: char) -> bool {
    sign.is_ascii_alphanumeric() || matches!(sign, '_' | '$')
}

fn without_numbers(signs: &[char]) -> String {
    let mut out = String::with_capacity(signs.len());
    let mut before = None;
    let mut at = 0;
    while let Some(&sign) = signs.get(at) {
        let starts = !before.is_some_and(is_of_word);
        let end = starts.then(|| end_of_number(signs, at)).flatten();
        if let Some(end) = end {
            out.push('?');
            before = signs.get(end.saturating_sub(1)).copied();
            at = end;
        } else {
            out.push(sign);
            before = Some(sign);
            at = at.saturating_add(1);
        }
    }
    out
}

/// Where a number ends that begins here, if one does and it is not the beginning of a word.
fn end_of_number(signs: &[char], from: usize) -> Option<usize> {
    let run = |from: usize, belongs: fn(&char) -> bool| {
        let left = signs.iter().skip(from);
        from.saturating_add(left.take_while(|sign| belongs(sign)).count())
    };
    let at = |place: usize| signs.get(place).copied();
    let ends = |end: &usize| !at(*end).is_some_and(is_of_word);

    if at(from) == Some('0') && matches!(at(from.saturating_add(1)), Some('x' | 'X')) {
        let digits = from.saturating_add(2);
        let end = run(digits, char::is_ascii_hexdigit);
        if end > digits && ends(&end) {
            return Some(end);
        }
    }
    let signed = usize::from(matches!(at(from), Some('-' | '+')));
    let digits = from.saturating_add(signed);
    let whole = run(digits, char::is_ascii_digit);
    if whole == digits {
        return None;
    }
    let point = whole.saturating_add(1);
    let part = run(point, char::is_ascii_digit);
    let part = (at(whole) == Some('.') && part > point).then_some(part);
    let power = |from: usize| {
        let sign = from.saturating_add(1);
        let digits = sign.saturating_add(usize::from(matches!(at(sign), Some('-' | '+'))));
        let end = run(digits, char::is_ascii_digit);
        (matches!(at(from), Some('e' | 'E')) && end > digits).then_some(end)
    };
    [part.and_then(power), part, power(whole), Some(whole)]
        .into_iter()
        .flatten()
        .find(ends)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_about_anybody_is_left_in_a_statement() {
        let said = "SELECT  *\n FROM users -- who\n WHERE name = 'it''s \\'me' AND `a``b 1` > 12.5e3 LIMIT 5";
        assert_eq!(
            bare(said, 1024),
            "SELECT * FROM users WHERE name = ? AND `a``b ?` > ? LIMIT ?"
        );
        assert_eq!(bare("  \n", 1024), "<unknown>");
        assert_eq!(bare("  /* nothing */ ", 1024), "");
        assert_eq!(
            bare("SELECT a1, 1a, 0x1F, x-3", 1024),
            "SELECT a1, 1a, ?, x-?"
        );
    }

    #[test]
    fn a_long_statement_is_cut_off() {
        let long = "abc ".repeat(100);
        assert_eq!(bare(&long, 128).len(), 128);
        assert!(bare(&long, 128).ends_with("..."));
    }

    #[test]
    fn a_statement_is_told_by_what_it_is_and_not_by_its_values() {
        assert_eq!(fingerprint("SELECT 1"), fingerprint("SELECT   27"));
        assert_ne!(fingerprint("SELECT 1"), fingerprint("SELECT a"));
        assert_eq!(fingerprint("SELECT 1").len(), 16);
    }
}
