//! Finding a piece of furniture in a file, and what it has, without reading all of it as JSON: what is around it
//! is to stay as it was written.

use std::ops::Range;

use super::reader::small;
use super::writer::after_gaps;

/// From where to where something is in a text, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Spot {
    pub(super) start: usize,
    pub(super) end: usize,
}

impl Spot {
    pub(super) const fn range(self) -> Range<usize> {
        self.start..self.end
    }

    /// A text with something else in this place.
    pub(super) fn replaced(self, text: &str, with: &str) -> String {
        let front = text.get(..self.start).unwrap_or_default();
        let back = text.get(self.end..).unwrap_or_default();
        format!("{front}{with}{back}")
    }
}

/// What is no more than a gap to the patterns of the emulator.
const fn is_gap(sign: char) -> bool {
    matches!(sign, ' ' | '\t'..='\r')
}

/// What is behind a name in quotes and its colon, if this is what a text begins with.
fn behind_name<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let text = text.strip_prefix('"')?;
    let (front, back) = text.split_at_checked(name.len())?;
    let back = (front == name).then_some(back)?.strip_prefix('"')?;
    let back = back.trim_start_matches(is_gap).strip_prefix(':')?;
    Some(back.trim_start_matches(is_gap))
}

/// How long the text in quotes is that something begins with, quotes and all.
fn quoted(text: &str) -> Option<usize> {
    let mut signs = text.char_indices();
    signs.next().filter(|&(_, sign)| sign == '"')?;
    while let Some((at, sign)) = signs.next() {
        match sign {
            '"' => return at.checked_add(1),
            '\\' => {
                let ends_line =
                    |sign| matches!(sign, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
                signs.next().filter(|&(_, sign)| !ends_line(sign))?;
            }
            _ => {}
        }
    }
    None
}

fn digits(text: &str) -> usize {
    text.bytes().take_while(u8::is_ascii_digit).count()
}

/// How long the number is that something begins with. `may_have_power` is whether it may have an `e` in it.
fn numeral(text: &str, may_have_power: bool) -> Option<usize> {
    let from = usize::from(text.starts_with('-'));
    let rest = |at: usize| text.get(at..).unwrap_or_default();
    let mut end = from.saturating_add(Some(digits(rest(from))).filter(|&count| count > 0)?);
    if let Some(part) = rest(end).strip_prefix('.')
        && digits(part) > 0
    {
        end = end.saturating_add(1).saturating_add(digits(part));
    }
    if let Some(power) = rest(end)
        .strip_prefix(['e', 'E'])
        .filter(|_| may_have_power)
    {
        let sign = usize::from(power.starts_with(['+', '-']));
        let count = digits(power.get(sign..).unwrap_or_default());
        if count > 0 {
            end = end
                .saturating_add(1)
                .saturating_add(sign)
                .saturating_add(count);
        }
    }
    Some(end)
}

/// How long the word or number is that something begins with.
fn plain(text: &str, may_have_power: bool) -> Option<usize> {
    let word = ["true", "false", "null"]
        .into_iter()
        .find(|word| text.starts_with(word));
    word.map(str::len).or_else(|| numeral(text, may_have_power))
}

/// The places in a text at which there are quotes.
fn quotes(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.match_indices('"')
        .filter_map(|(at, _)| Some((at, text.get(at..)?)))
}

/// Finds a field whose value `measure` knows the length of. What comes out is where the value is.
fn field(text: &str, name: &str, measure: impl Fn(&str) -> Option<usize>) -> Option<Spot> {
    quotes(text).find_map(|(_, rest)| {
        let value = behind_name(rest, name)?;
        let start = text.len().checked_sub(value.len())?;
        let end = start.checked_add(measure(value)?)?;
        Some(Spot { start, end })
    })
}

/// A piece with another text in a field, if it has that.
pub(super) fn with_text(piece: &str, name: &str, value: &str) -> String {
    let Some(spot) = field(piece, name, quoted) else {
        return piece.to_owned();
    };
    let value = value.replace('\\', "\\\\").replace('"', "\\\"");
    spot.replaced(piece, &format!("\"{value}\""))
}

/// A piece with another word or number in a field, if it has one there.
pub(super) fn with_plain(piece: &str, name: &str, value: &str) -> String {
    let ends = |rest: &str| rest.trim_start_matches(is_gap).starts_with([',', '}']);
    let measure = |text: &str| {
        let length = plain(text, false)?;
        text.get(length..).is_some_and(ends).then_some(length)
    };
    let spot = field(piece, name, measure);
    spot.map_or_else(|| piece.to_owned(), |spot| spot.replaced(piece, value))
}

/// Where the value of a field is of the piece that is at some place.
pub(super) fn value_of(text: &str, piece: Spot, name: &str) -> Option<Spot> {
    let inside = text.get(piece.range())?;
    let spot = field(inside, name, |text| {
        quoted(text).or_else(|| plain(text, true))
    })?;
    Some(Spot {
        start: spot.start.checked_add(piece.start)?,
        end: spot.end.checked_add(piece.start)?,
    })
}

/// Where a piece is, with its braces, by its name written small. It is looked for in one part of the file only, if that is
/// said.
pub(super) fn named(text: &str, piece: &str, section: Option<&str>) -> Option<Spot> {
    let (mut from, mut to) = (0, text.len());
    if let Some(section) = section {
        let other = match section {
            "wallitemtypes" => "roomitemtypes",
            _ => "wallitemtypes",
        };
        from = text.find(&format!("\"{section}\""))?;
        to = text
            .find(&format!("\"{other}\""))
            .filter(|&other| other > from)
            .unwrap_or(to);
    }
    let part = text.get(..to)?;
    let mut at = from;
    loop {
        at = at.checked_add(part.get(at..)?.find('"')?)?;
        let rest = part.get(at..)?;
        let is_name = rest
            .get(1..10)
            .is_some_and(|name| name.eq_ignore_ascii_case("classname"));
        let value = is_name
            .then(|| behind_name(rest, rest.get(1..10)?))
            .flatten();
        let Some((value, length)) = value.and_then(|value| Some((value, quoted(value)?))) else {
            at = at.checked_add(1)?;
            continue;
        };
        let name = value.get(1..length.checked_sub(1)?)?;
        if small(name).as_deref() == Some(piece) {
            let start = opening(text, at)?;
            let end = closing(text, start)?;
            return Some(Spot { start, end });
        }
        at = part.len().checked_sub(value.len())?.checked_add(length)?;
    }
}

/// The brace that something is in. Quotes are not looked at.
fn opening(text: &str, from: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for (at, sign) in text.get(..=from)?.bytes().enumerate().rev() {
        match sign {
            b'}' => depth = depth.saturating_add(1),
            b'{' if depth == 0 => return Some(at),
            b'{' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    None
}

/// What is behind the brace that closes the one at some place.
fn closing(text: &str, open: usize) -> Option<usize> {
    let mut depth = 0_usize;
    let mut is_quoted = false;
    let mut signs = text.bytes().enumerate().skip(open);
    while let Some((at, sign)) = signs.next() {
        match sign {
            b'\\' if is_quoted => drop(signs.next()),
            b'"' => is_quoted = !is_quoted,
            _ if is_quoted => {}
            b'{' => depth = depth.saturating_add(1),
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return at.checked_add(1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Where the first piece goes in one part of a file: behind the bracket that opens its list.
pub(super) fn list_of(text: &str, section: &str) -> Option<usize> {
    let from = text.find(&format!("\"{section}\""))?;
    let from = from.checked_add(text.get(from..)?.find("\"furnitype\"")?)?;
    let mut is_quoted = false;
    let mut signs = text.bytes().enumerate().skip(from);
    while let Some((at, sign)) = signs.next() {
        match sign {
            b'\\' if is_quoted => drop(signs.next()),
            b'"' => is_quoted = !is_quoted,
            b'[' if !is_quoted => return at.checked_add(1),
            _ => {}
        }
    }
    None
}

/// A text without a piece, and without one of the commas around it. `plain` is the same text without remarks.
pub(super) fn removed(text: &str, plain: &str, piece: Spot) -> String {
    let behind = plain.get(piece.end..).unwrap_or_default();
    let next = after_gaps(behind);
    let front = text.get(..piece.start).unwrap_or_default();
    if let Some(after) = next.strip_prefix(',') {
        let end = plain.len().saturating_sub(after.len());
        let front = front.trim_end_matches([' ', '\t']);
        let front = front
            .strip_suffix('\n')
            .map_or(front, |front| front.strip_suffix('\r').unwrap_or(front));
        return format!("{front}{}", text.get(end..).unwrap_or_default());
    }
    let before = plain.get(..piece.start).unwrap_or_default();
    let before = before
        .trim_end_matches(super::jsonc::is_gap)
        .strip_suffix(',');
    let front = before
        .and_then(|before| text.get(..before.len()))
        .unwrap_or(front);
    format!("{front}{}", text.get(piece.end..).unwrap_or_default())
}
