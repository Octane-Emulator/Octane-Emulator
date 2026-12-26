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
}

/// What the filter makes of a text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judgement {
    /// This may be read.
    Shown(String),
    /// Nobody is to read any of it.
    Hidden,
    /// Nobody is to read any of it, and whoever wrote it is to answer for it.
    Reported,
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
    sees_through: bool,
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

        if self.words.iter().any(|word| word.is_reported && has(word)) {
            return Judgement::Reported;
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
