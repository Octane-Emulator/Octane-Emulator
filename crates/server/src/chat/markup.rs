//! Taking out of a text what is meant for a browser.

/// Elements that start a line of their own, which keep the words on either side of them apart.
const BLOCKS: [&str; 34] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "body",
    "br",
    "center",
    "dd",
    "div",
    "dl",
    "dt",
    "fieldset",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "html",
    "li",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "td",
    "tr",
    "ul",
];

/// Elements with something in them that nobody reads.
const UNREAD: [&str; 2] = ["script", "style"];

/// Signs that have a name because they mean something else by themselves.
const MARKS: [(&str, char); 8] = [
    ("amp", '&'),
    ("AMP", '&'),
    ("lt", '<'),
    ("LT", '<'),
    ("gt", '>'),
    ("GT", '>'),
    ("quot", '"'),
    ("QUOT", '"'),
];

/// The names of the signs that English does without, in their own order, of which the first is
/// [`FIRST_LATIN`]. A browser knows these without a `;` after them.
const LATIN: &str = "\
    nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg \
    plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 \
    iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml \
    Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave \
    Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil \
    egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde \
    ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";

/// A space that no line is broken at.
const FIRST_LATIN: u32 = 0xa0;

/// How often a text may still come out different before it is taken for a trick.
const PASSES: usize = 5;

/// What is left of a text that somebody writes once nothing in it is markup any more, however often
/// it was written as something else. `None` when there is no end to that.
#[must_use]
pub fn settle(text: &str) -> Option<String> {
    let mut text = text.to_owned();
    for _ in 0..=PASSES {
        let read = without_markup(&text);
        if read.to_lowercase() == text.to_lowercase() {
            return Some(text);
        }
        text = read;
    }
    None
}

/// A text as a browser would show it: without its tags and comments, with every gap one space wide,
/// and with the signs written out that a text has to have by another name.
///
/// Signs are known by their numbers, and by the names that go back to the first browsers, such as
/// `&eacute;`. The reference implementation knows some two thousand names more, such as `&hearts;`;
/// here those stay as they were typed.
#[must_use]
pub fn without_markup(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut has_gap = false;
    let mut show = |c: char| {
        match c {
            ' ' | '\t' | '\n' | '\r' | '\x0c' | '\u{a0}' => has_gap = true,
            // They take no room and only hide words from a filter.
            '\u{200b}' | '\u{ad}' => {}
            c => {
                if has_gap && !shown.is_empty() {
                    shown.push(' ');
                }
                has_gap = false;
                shown.push(c);
            }
        }
    };

    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(tag) = Tag::read(rest) {
            if tag.breaks {
                show(' ');
            }
            rest = tag.rest;
        } else if let Some((sign, after)) = sign(rest) {
            show(sign);
            rest = after;
        } else {
            show(c);
            rest = rest.strip_prefix(c).unwrap_or_default();
        }
    }
    shown
}

/// Something at the start of a text that is not shown.
struct Tag<'a> {
    /// Whether what follows is on another line.
    breaks: bool,
    /// What follows it.
    rest: &'a str,
}

impl<'a> Tag<'a> {
    fn read(text: &'a str) -> Option<Self> {
        let inside = text.strip_prefix('<')?;
        let hidden = |rest| Self {
            breaks: false,
            rest,
        };
        if let Some(comment) = inside.strip_prefix("!--") {
            return Some(hidden(after(comment, "-->")));
        }
        if inside.starts_with(['!', '?']) {
            return Some(hidden(after(inside, ">")));
        }

        let named = inside.strip_prefix('/').unwrap_or(inside);
        let is_end = named.len() < inside.len();
        if !named.starts_with(|c: char| c.is_ascii_alphabetic()) {
            // `</3` is a comment to a browser, and `<3` a heart.
            return (is_end && !named.is_empty()).then(|| hidden(after(named, ">")));
        }
        let name = named
            .split(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>'))
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        let mut rest = after_attributes(named);
        if !is_end && UNREAD.contains(&name.as_str()) {
            let end = format!("</{name}");
            let found = rest.to_ascii_lowercase().find(&end);
            rest = found.and_then(|end| rest.get(end..)).unwrap_or_default();
        }
        Some(Self {
            breaks: BLOCKS.contains(&name.as_str()),
            rest,
        })
    }
}

/// What follows this in a text, or nothing if it is not in it.
fn after<'a>(text: &'a str, end: &str) -> &'a str {
    text.split_once(end).map_or("", |(_, rest)| rest)
}

/// What follows a tag, whose end may also be written between quotes in it without being one.
fn after_attributes(tag: &str) -> &str {
    let mut quote = None;
    let mut before = ' ';
    for (index, c) in tag.char_indices() {
        if let Some(open) = quote {
            quote = Some(open).filter(|&open| open != c);
        } else if c == '>' {
            return tag
                .get(index..)
                .and_then(|end| end.strip_prefix('>'))
                .unwrap_or_default();
        } else if before == '=' && matches!(c, '"' | '\'') {
            quote = Some(c);
        }
        if !c.is_ascii_whitespace() {
            before = c;
        }
    }
    ""
}

/// The sign a text starts with, if it is written by its number or name, and what follows it.
fn sign(text: &str) -> Option<(char, &str)> {
    let written = text.strip_prefix('&')?;
    let (sign, rest) = match written.strip_prefix('#') {
        Some(number) => numbered(number)?,
        None => named(written)?,
    };
    Some((sign, rest.strip_prefix(';').unwrap_or(rest)))
}

/// The sign of a number, which a browser shows something for even when there is no such sign.
fn numbered(text: &str) -> Option<(char, &str)> {
    let hex = text.strip_prefix(['x', 'X']);
    let (digits, radix) = hex.map_or((text, 10), |digits| (digits, 16));
    let rest = digits.trim_start_matches(|c: char| c.is_digit(radix));
    let number = digits.strip_suffix(rest).filter(|n| !n.is_empty())?;
    let sign = u32::from_str_radix(number, radix)
        .ok()
        .and_then(char::from_u32);
    Some((sign.unwrap_or(char::REPLACEMENT_CHARACTER), rest))
}

fn named(text: &str) -> Option<(char, &str)> {
    let latin = LATIN
        .split(' ')
        .zip(FIRST_LATIN..)
        .filter_map(|(name, sign)| Some((name, char::from_u32(sign)?)));
    MARKS
        .into_iter()
        .chain(latin)
        .find_map(|(name, sign)| Some((sign, text.strip_prefix(name)?)))
}

#[cfg(test)]
mod tests {
    use super::{settle, without_markup};

    #[test]
    fn what_a_browser_would_show_is_left() {
        for (text, shown) in [
            ("<a href=\"x>y\" title='>'>link</a>", "link"),
            ("<a href=x\">link</a>", "link"),
            ("a<div>b</div>c", "a b c"),
            ("a<Script>if (a < b) {}</SCRIPT>b", "ab"),
            ("a<style>b", "a"),
            ("I </3 you> all", "I all"),
            ("a <!doctype x> b <?php ?> c", "a b c"),
            ("a</", "a</"),
            ("<!-- never closed", ""),
            ("&#x41;&#66;&quot;&lt", "AB\"<"),
            ("&#xZ; &#; &#99999999;", "&#xZ; &#; \u{fffd}"),
            ("&yuml;&Agrave;&nbsp;&notit;", "ÿÀ ¬it;"),
            ("&hearts;", "&hearts;"),
            ("d\u{ad}a\u{200b}mn", "damn"),
        ] {
            assert_eq!(without_markup(text), shown, "{text:?}");
        }
    }

    #[test]
    fn markup_that_hides_itself_is_found_out_or_refused() {
        assert_eq!(settle("&lt;b&gt;hi").as_deref(), Some("hi"));
        assert_eq!(settle("plain text").as_deref(), Some("plain text"));
        let hidden = |times: usize| format!("&{}lt;", "amp;".repeat(times));
        assert_eq!(settle(&hidden(4)).as_deref(), Some("<"));
        assert_eq!(settle(&hidden(5)), None);
    }
}
