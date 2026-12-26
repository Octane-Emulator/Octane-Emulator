//! Putting something harmless in the place of words nobody should read.
//!
//! A word is found wherever its letters stand in a row, inside other words too.

use std::borrow::Cow;

/// What is read in the place of a word the room does not allow.
pub(super) const MASK: &str = "bobba";

/// The text without the words a room does not allow. Only the capitals of the English alphabet are
/// taken for their small letters, as the reference implementation does here.
pub(super) fn censor<'a>(text: &'a str, words: &[String]) -> Cow<'a, str> {
    mask(text, words, MASK, |c| c.to_ascii_lowercase())
}

/// The text without the words somebody does not want to read, in any capitals.
pub(super) fn veil<'a>(text: &'a str, words: &[String], mask_with: &str) -> Cow<'a, str> {
    mask(text, words, mask_with, fold)
}

fn mask<'a>(
    text: &'a str,
    words: &[String],
    mask_with: &str,
    fold: impl Fn(char) -> char,
) -> Cow<'a, str> {
    let mut text = Cow::Borrowed(text);
    for word in words {
        let word: Vec<char> = word.chars().map(&fold).collect();
        if let Some(masked) = replace(&text, &word, mask_with, &fold) {
            text = Cow::Owned(masked);
        }
    }
    text
}

/// The text with every occurrence of the word replaced, or nothing if there is none. The word is
/// given folded.
fn replace(text: &str, word: &[char], with: &str, fold: &impl Fn(char) -> char) -> Option<String> {
    if word.is_empty() {
        return None;
    }
    let mut masked = String::new();
    let mut found = false;
    let mut rest = text.chars();
    loop {
        let mut ahead = rest.clone();
        if word.iter().all(|&c| ahead.next().map(fold) == Some(c)) {
            masked.push_str(with);
            found = true;
            rest = ahead;
        } else if let Some(c) = rest.next() {
            masked.push(c);
        } else {
            return found.then_some(masked);
        }
    }
}

/// What a letter has in common with its capital. A letter that becomes several in the other case
/// stays as it is, so that a text and a word keep their lengths.
fn fold(c: char) -> char {
    let upper = only(c.to_uppercase()).unwrap_or(c);
    match upper {
        // Java has a plain `i` for the capital with a dot, where Unicode has that and a mark.
        'İ' => 'i',
        _ => only(upper.to_lowercase()).unwrap_or(upper),
    }
}

/// The one letter there is, if there is only one.
fn only(mut letters: impl Iterator<Item = char>) -> Option<char> {
    let first = letters.next();
    letters.next().map_or(first, |_| None)
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::{censor, veil};

    fn words(words: &[&str]) -> Vec<String> {
        words.iter().map(|&word| word.to_owned()).collect()
    }

    #[test]
    fn a_word_is_masked_wherever_it_stands() {
        assert_eq!(
            censor("Darn, DARNing darn", &words(&["darn"])),
            "bobba, bobbaing bobba"
        );
    }

    #[test]
    fn only_somebodys_own_words_are_found_in_any_alphabet() {
        assert_eq!(censor("ÉTÉ", &words(&["été"])), "ÉTÉ");
        assert_eq!(veil("ÉTÉ", &words(&["été"]), "***"), "***");
    }

    #[test]
    fn a_text_without_the_words_is_left_alone() {
        let text = veil("nothing to see", &words(&["darn", ""]), "bobba");
        assert!(matches!(text, Cow::Borrowed("nothing to see")));
    }

    /// The second word is looked for in what the first has left.
    #[test]
    fn words_are_taken_one_after_the_other() {
        assert_eq!(censor("ab", &words(&["b", "abobba"])), "bobba");
    }
}
