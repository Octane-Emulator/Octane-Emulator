//! What becomes of words that people filter, held to what the emulator's own classes make of the same.

use polaris_server::chat::packet::{self, Outcome};
use polaris_server::chat::words::{add_own, as_kept, own_word, room_word, take};

fn text(written: &str) -> String {
    let digits = written.strip_prefix('.').unwrap();
    let bytes = (0..digits.len()).step_by(2);
    let bytes = bytes.map(|at| u8::from_str_radix(&digits[at..at + 2], 16).unwrap());
    String::from_utf8(bytes.collect()).unwrap()
}

/// What somebody's client is told of a word they do not want to read, or no longer mind.
fn mask(words: &mut Vec<String>, word: &str, is_masked: bool) -> String {
    let Some(word) = own_word(word) else {
        return super::hex(&packet::word_masked(Outcome::Nothing, "").unwrap());
    };
    let kept = as_kept(&word);
    let outcome = match is_masked {
        true if add_own(words, &kept) => Outcome::Added,
        false if take(words, &kept) => Outcome::Taken,
        _ => Outcome::Nothing,
    };
    super::hex(&packet::word_masked(outcome, &word).unwrap())
}

#[test]
#[ignore = "words.txt is made, and is still to be put into tests/golden by hand"]
fn words_are_kept_and_told_as_in_the_emulator() {
    let path = std::env::var("POLARIS_WORDS_GOLDEN")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/words.txt").into());
    let golden = std::fs::read_to_string(path).unwrap();
    let mut words = Vec::new();
    let mut compared = 0;
    for whole in golden.lines() {
        let line: Vec<&str> = whole.split('\t').collect();
        let (ours, theirs) = match line[..] {
            ["somebody"] => {
                words.clear();
                continue;
            }
            ["mask", word, sent] => (mask(&mut words, &text(word), true), sent),
            ["unmask", word, sent] => (mask(&mut words, &text(word), false), sent),
            ["masked", sent] => (super::hex(&packet::masked_words(&words).unwrap()), sent),
            ["banned", sent] => (super::hex(&packet::banned_words(&words).unwrap()), sent),
            ["ban", word, "-"] => {
                assert_eq!(room_word(&text(word)), None, "{whole}");
                compared += 1;
                continue;
            }
            ["ban", word, kept] => {
                assert_eq!(room_word(&text(word)), Some(text(kept)), "{whole}");
                compared += 1;
                continue;
            }
            _ => continue,
        };
        assert_eq!(ours, theirs, "{whole}");
        compared += 1;
    }
    assert_eq!(compared, 1214);
}
