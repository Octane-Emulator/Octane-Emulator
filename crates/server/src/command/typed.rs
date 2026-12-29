/// How long somebody is muted for who is muted without saying how long, in seconds: a year.
const MUTED_FOR: i64 = 365 * 24 * 60 * 60;
/// How long somebody can be muted for at a time.
const MUTED_FOR_AT_MOST: i64 = 10 * MUTED_FOR;

/// A line with a colon in front, taken apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    /// All of it but the colon.
    pub line: String,
    words: Vec<String>,
}

impl Typed {
    /// Takes a line apart, or says that it has no colon in front, or nothing behind it.
    #[must_use]
    pub fn read(line: &str) -> Option<Self> {
        let line = line.strip_prefix(':')?;
        let words: Vec<String> = line
            .trim_matches(|sign| sign <= ' ')
            .split([' ', '\t', '\n', '\u{b}', '\u{c}', '\r'])
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect();
        (!words.is_empty()).then(|| Self {
            line: line.to_owned(),
            words,
        })
    }

    /// The word that says what to do.
    #[must_use]
    pub fn word(&self) -> &str {
        self.words.first().map_or("", String::as_str)
    }

    /// The words after it, of which the first is 0.
    #[must_use]
    pub fn argument(&self, index: usize) -> Option<&str> {
        let index = index.checked_add(1)?;
        self.words.get(index).map(String::as_str)
    }

    /// How many words there are after it.
    #[must_use]
    pub fn arguments(&self) -> usize {
        self.words.len().saturating_sub(1)
    }

    /// The one word after it, or `None` when there are none or more.
    #[must_use]
    pub fn only_argument(&self) -> Option<&str> {
        (self.arguments() == 1).then(|| self.argument(0)).flatten()
    }

    /// The words from this one on.
    pub(crate) fn from(&self, first: usize) -> &[String] {
        let first = first.saturating_add(1);
        self.words.get(first..).unwrap_or_default()
    }

    /// The words from this one on, for somebody to read. There is a space after each, the last as
    /// well.
    #[must_use]
    pub fn text(&self, from: usize) -> String {
        self.words
            .iter()
            .skip(from.saturating_add(1))
            .flat_map(|word| [word.as_str(), " "])
            .collect()
    }

    /// The words after it, with a space before each, but for a number at their end, which is given apart.
    #[must_use]
    pub fn timed(&self) -> (String, Option<i32>) {
        let mut words = self.words.get(1..).unwrap_or_default();
        let number = words.last().and_then(|word| word.parse().ok());
        if number.is_some() {
            words = words.split_last().map_or(words, |(_, before)| before);
        }
        let text = words.iter().flat_map(|word| [" ", word.as_str()]);
        (text.collect(), number)
    }
}

/// For how many seconds somebody is to be muted, by what was typed for it, which may be nothing.
/// `None` when it is no number of seconds.
#[must_use]
pub fn mute_seconds(typed: Option<&str>) -> Option<i32> {
    let Some(typed) = typed else {
        return i32::try_from(MUTED_FOR).ok();
    };
    let is_number = typed.len() <= 18 && typed.bytes().all(|b| b.is_ascii_digit());
    let seconds: i64 = typed.parse().ok().filter(|_| is_number)?;
    let seconds = seconds.min(MUTED_FOR_AT_MOST);
    i32::try_from(seconds).ok().filter(|&seconds| seconds > 0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{Typed, mute_seconds};

    fn read(line: &str) -> Vec<String> {
        Typed::read(line).map_or_else(Vec::new, |typed| typed.words)
    }

    #[test]
    fn a_line_is_taken_apart_where_there_is_space() {
        assert_eq!(read(":say  Bob\thi there "), ["say", "Bob", "hi", "there"]);
        assert_eq!(read(": sit"), ["sit"]);
        assert_eq!(read("::sit"), [":sit"]);
        for line in ["", "sit", " :sit", ":", ":  "] {
            assert!(Typed::read(line).is_none(), "{line:?}");
        }
    }

    #[test]
    fn what_comes_after_the_word_is_counted_from_there() {
        let typed = Typed::read(":say Bob hi there").unwrap();
        assert_eq!(typed.word(), "say");
        assert_eq!(typed.arguments(), 3);
        assert_eq!(typed.argument(0), Some("Bob"));
        assert_eq!(typed.argument(3), None);
        assert_eq!(typed.only_argument(), None);
        assert_eq!(typed.text(1), "hi there ");
        assert_eq!(typed.text(3), "");
        assert_eq!(
            Typed::read(":push Bob").unwrap().only_argument(),
            Some("Bob")
        );
    }

    #[test]
    fn somebody_is_muted_for_seconds() {
        assert_eq!(mute_seconds(None), Some(31_536_000));
        assert_eq!(mute_seconds(Some("60")), Some(60));
        assert_eq!(mute_seconds(Some("999999999999999999")), Some(315_360_000));
        for unclear in ["", "0", "-1", "+1", "1.5", "9999999999999999999", "day"] {
            assert_eq!(mute_seconds(Some(unclear)), None, "{unclear}");
        }
    }
}
