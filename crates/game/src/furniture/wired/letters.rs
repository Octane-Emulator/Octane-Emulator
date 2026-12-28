//! Texts the way the client and the reference implementation see them: by units of sixteen bits, and with
//! capital and small letters alike.

/// How long a text is in the client's units.
pub(super) fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// As much of a text as there is room for.
pub(super) fn cut(text: &str, most: usize) -> String {
    let mut length = 0;
    let fits = |character: &char| {
        length += character.len_utf16();
        length <= most
    };
    text.chars().take_while(fits).collect()
}

/// A text without what no line of text has.
pub(super) fn on_one_line(text: &str) -> String {
    text.replace(['\t', '\r', '\n'], "")
}

/// A letter as it is compared where capitals are as good as small ones.
pub(super) fn fold(letter: char) -> char {
    let capital = only(letter.to_uppercase(), letter);
    only(capital.to_lowercase(), capital)
}

/// Whether two texts are the same but for capitals.
pub(super) fn is_same(one: &str, other: &str) -> bool {
    one.chars().map(fold).eq(other.chars().map(fold))
}

/// The letter another turns into, if it does not turn into several.
fn only(mut letters: impl Iterator<Item = char>, otherwise: char) -> char {
    match (letters.next(), letters.next()) {
        (Some(letter), None) => letter,
        _ => otherwise,
    }
}

#[cfg(test)]
mod tests {
    use super::{cut, is_same};

    #[test]
    fn capitals_are_as_good_as_small_letters() {
        assert!(is_same("PERCHÉ", "perché"));
        assert!(is_same("Straße", "STRAßE"));
        assert!(!is_same("strasse", "straße"));
    }

    #[test]
    fn a_letter_that_takes_two_units_is_not_cut_in_half() {
        assert_eq!(cut("a🙂b", 2), "a");
        assert_eq!(cut("a🙂b", 3), "a🙂");
    }
}
