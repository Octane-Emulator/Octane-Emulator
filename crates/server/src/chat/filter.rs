//! Taking out words that nobody should read.

use unicode_normalization::UnicodeNormalization;

/// A word the hotel does not want to read, and what is to be done about it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Word {
    /// The word.
    pub text: String,
    /// What is read in its place.
    pub replacement: String,
    /// Whether nothing with this word in it is shown at all.
    pub hides: bool,
    /// Whether somebody who uses it is reported, and muted for it.
    pub is_reported: bool,
    /// For how many seconds somebody is muted who writes it to a friend, if that is any.
    pub mute_for: i32,
}

/// What the filter makes of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judgement {
    /// This may be read.
    Shown(String),
    /// Nobody is to read any of it.
    Hidden,
    /// Nobody is to read any of it, and whoever wrote it is to answer for this word.
    Reported(String),
}

/// The words, and how they are looked for.
///
/// A text in which a word is found comes out in small letters, and as plain as the filter has read
/// it: that is how the reference implementation gives it back. One without any is left alone.
///
/// # Differences from the reference implementation
///
/// Words are looked for in small letters whatever the database has. The reference implementation
/// takes one with a capital in it for found and then does not find it to replace, so the text loses
/// its capitals and keeps the word.
///
/// For words that hide a text, it takes a capital `I` for an `l` before it looks at capitals, which
/// finds `heIIo` and misses `SHIT`. Here the text is looked at both ways.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WordFilter {
    words: Vec<Word>,
    pub(super) sees_through: bool,
}

impl WordFilter {
    /// A filter for these words, that sees through [other signs](plain) or does not.
    #[must_use]
    pub fn new(words: impl IntoIterator<Item = Word>, sees_through: bool) -> Self {
        let words = words
            .into_iter()
            .filter(|word| !word.text.is_empty())
            .map(|word| Word {
                text: word.text.to_lowercase(),
                ..word
            })
            .collect();
        Self {
            words,
            sees_through,
        }
    }

    /// The same filter for other words.
    #[must_use]
    pub fn with_words(&self, words: impl IntoIterator<Item = Word>) -> Self {
        Self::new(words, self.sees_through)
    }

    /// What becomes of a text.
    #[must_use]
    pub fn judge(&self, text: &str) -> Judgement {
        let lower = text.to_lowercase();
        let read = plain(&lower);
        let read_first = plain(text).to_lowercase();
        let has = |word: &Word| read.contains(&word.text) || read_first.contains(&word.text);

        let mut words = self.words.iter();
        if let Some(word) = words.find(|word| word.is_reported && has(word)) {
            return Judgement::Reported(word.text.clone());
        }
        if self.words.iter().any(|word| word.hides && has(word)) {
            return Judgement::Hidden;
        }

        let mut filtered = if self.sees_through { read } else { lower };
        let mut found = false;
        for word in &self.words {
            if filtered.contains(&word.text) {
                filtered = filtered.replace(&word.text, &word.replacement);
                found = true;
            }
        }
        Judgement::Shown(if found { filtered } else { text.to_owned() })
    }

    /// Whether there is any word in a text, whatever is to be done about it, as it is written or as it reads after this.
    #[must_use]
    pub fn finds(&self, text: &str, read: impl Fn(&str) -> String) -> bool {
        let folded = read(text);
        let mut words = self.words.iter();
        words.any(|word| {
            replace_ignoring_case(text, word).is_some() || folded.contains(&read(&word.text))
        })
    }

    /// What is left of a text once every word has its replacement, whatever else is to be done about
    /// it. The rest keeps its capitals.
    #[must_use]
    pub fn replace(&self, text: &str) -> String {
        self.replace_and_find(text).0
    }

    /// The same, and every word that was in it.
    #[must_use]
    pub fn replace_and_find(&self, text: &str) -> (String, Vec<&Word>) {
        let mut replaced = if self.sees_through {
            plain(text)
        } else {
            text.to_owned()
        };
        let mut found = Vec::new();
        for word in &self.words {
            if let Some(without) = replace_ignoring_case(&replaced, word) {
                replaced = without;
                found.push(word);
            }
        }
        if found.is_empty() {
            text.clone_into(&mut replaced);
        }
        (replaced, found)
    }
}

/// A text with a word replaced wherever it is in it, or `None` when it is nowhere. There can be much text and there are many
/// words, most of which are not in it, and so nothing is written anew before one is found.
fn replace_ignoring_case(text: &str, word: &Word) -> Option<String> {
    let first = word.text.chars().next()?;
    let mut replaced = String::new();
    let mut done = 0;
    for (at, letter) in text.char_indices() {
        if at < done || !begins(letter, first) {
            continue;
        }
        let rest = text.get(at..).unwrap_or_default();
        if let Some(after) = after_word(rest, &word.text) {
            replaced.push_str(text.get(done..at).unwrap_or_default());
            replaced.push_str(&word.replacement);
            done = text.len() - after.len();
        }
    }
    // A word is never empty, and so something is done once one was found.
    (done > 0).then(|| replaced + text.get(done..).unwrap_or_default())
}

/// Whether a letter in whichever size begins with a small one.
fn begins(letter: char, first: char) -> bool {
    if letter.is_ascii() {
        letter.to_ascii_lowercase() == first
    } else {
        letter.to_lowercase().next() == Some(first)
    }
}

/// What follows a word in small letters that a text begins with, in whichever.
fn after_word<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let mut wanted = word.chars();
    let mut letters = text.chars();
    while !wanted.as_str().is_empty() {
        for letter in letters.next()?.to_lowercase() {
            if wanted.next() != Some(letter) {
                return None;
            }
        }
    }
    Some(letters.as_str())
}

/// A text with everything that may stand for a letter written as that letter: accents and curls are
/// gone, `3` is an `e` and `$` an `s`. What is left has no other signs than English has.
#[must_use]
pub fn plain(text: &str) -> String {
    let letters: String = text
        .nfkd()
        .filter_map(|c| match without_stroke(c) {
            ',' | '.' | ';' | ':' | '\'' | '"' => Some(' '),
            'I' | '\u{1d7b}' | '\u{1da7}' => Some('l'),
            '1' | '|' => Some('i'),
            '2' => Some('z'),
            '3' => Some('e'),
            '4' => Some('a'),
            '5' | '$' => Some('s'),
            '8' => Some('b'),
            '0' => Some('o'),
            c => c.is_ascii().then_some(c),
        })
        .collect();

    let mut plain = String::with_capacity(letters.len());
    let mut is_after_accent = false;
    for c in letters.trim_matches(|c| c <= ' ').chars() {
        // Accents that stand by themselves, however many in a row.
        let is_accent = matches!(c, '^' | '`');
        if !is_accent {
            plain.push(c);
        } else if !is_after_accent {
            plain.push(' ');
        }
        is_after_accent = is_accent;
    }
    plain
}

/// A letter without the stroke through it, which is not an accent to Unicode. One comes out a
/// capital, as it does in the reference implementation.
const fn without_stroke(c: char) -> char {
    match c {
        'đ' | 'Đ' => 'd',
        'ł' | 'Ł' => 'l',
        'ŧ' | 'Ŧ' => 't',
        'ɨ' | 'Ɨ' => 'i',
        'ʉ' | 'Ʉ' => 'u',
        'ᵾ' => 'U',
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::{Word, WordFilter};

    fn filter(sees_through: bool) -> WordFilter {
        let word = |text: &str, replacement: &str| Word {
            text: text.to_owned(),
            replacement: replacement.to_owned(),
            hides: true,
            is_reported: true,
            mute_for: 0,
        };
        WordFilter::new([word("Damn", "darn"), word("élan", "")], sees_through)
    }

    #[test]
    fn words_are_replaced_and_the_rest_is_left_as_it_is() {
        let filter = filter(false);
        assert_eq!(filter.replace("DAMN It, dAmN!"), "darn It, darn!");
        assert_eq!(filter.replace("Mon ÉLAN"), "Mon ");
        assert_eq!(filter.replace("Dam nation, 1st"), "Dam nation, 1st");
        assert_eq!(filter.replace("dam"), "dam");
        assert_eq!(filter.replace("damdamndamn"), "damdarndarn");
        // One capital can be two small letters, and a word has to be all of them.
        let word = |text: &str| Word {
            text: text.to_owned(),
            ..Word::default()
        };
        let odd = WordFilter::new([word("i\u{307}s"), word("i")], false);
        assert_eq!(odd.replace("\u{130}S \u{130} I"), " \u{130} ");
    }

    #[test]
    fn a_text_is_only_read_another_way_when_there_is_a_word_in_it() {
        let filter = filter(true);
        assert_eq!(filter.replace("D4MN 1"), "darn i");
        assert_eq!(filter.replace("D4M 1"), "D4M 1");
    }
}
