use std::collections::HashMap;

use super::instruction::{ALL, Instruction};
use crate::knowledge::Texts;

/// The words that something is typed with, in this hotel.
#[derive(Debug, Clone)]
pub struct Vocabulary {
    /// What each word means, in small letters.
    meanings: HashMap<String, &'static Instruction>,
    /// The first word for each instruction, which is the one people are told of.
    listed: Vec<(&'static Instruction, String)>,
}

impl Vocabulary {
    /// The words these texts have, and the usual ones for what they do not mention.
    #[must_use]
    pub fn new(texts: &Texts) -> Self {
        let mut meanings = HashMap::new();
        let mut listed = Vec::with_capacity(ALL.len());
        for instruction in &ALL {
            let words = match instruction.words_text {
                Some(text) => texts.say(text, instruction.words),
                None => instruction.words.to_owned(),
            };
            let mut words = words.split(';').filter(|word| !word.is_empty()).peekable();
            if let Some(first) = words.peek() {
                listed.push((instruction, (*first).to_owned()));
            }
            meanings.extend(words.map(|word| (word.to_lowercase(), instruction)));
        }
        Self { meanings, listed }
    }

    /// What a word means, in whichever letters it is written.
    #[must_use]
    pub fn meaning(&self, word: &str) -> Option<&'static Instruction> {
        self.meanings.get(&word.to_lowercase()).copied()
    }

    /// What there is to be typed, and the first word for each.
    pub fn listed(&self) -> impl Iterator<Item = (&'static Instruction, &str)> {
        self.listed
            .iter()
            .map(|(instruction, word)| (*instruction, word.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::Vocabulary;
    use crate::command::Verb;
    use crate::command::instruction::ALL;
    use crate::knowledge::Texts;

    fn vocabulary(texts: &[(&str, &str)]) -> Vocabulary {
        let texts = texts
            .iter()
            .map(|(name, text)| ((*name).to_owned(), (*text).to_owned()));
        Vocabulary::new(&Texts::new(texts.collect()))
    }

    fn verb(vocabulary: &Vocabulary, word: &str) -> Option<Verb> {
        vocabulary.meaning(word).map(|meaning| meaning.verb)
    }

    #[test]
    fn a_hotel_has_words_of_its_own() {
        let words = vocabulary(&[
            ("commands.keys.cmd_sit", "siediti;Seduto"),
            ("commands.keys.cmd_lay", ""),
        ]);
        assert_eq!(verb(&words, "SIEDITI"), Some(Verb::Sit));
        assert_eq!(verb(&words, "seduto"), Some(Verb::Sit));
        assert_eq!(verb(&words, "sit"), None, "not any more");
        assert_eq!(verb(&words, "lay"), None, "nobody can");
        assert_eq!(verb(&words, "stand"), Some(Verb::Stand), "as usual");
        assert_eq!(verb(&words, ""), None);
    }

    #[test]
    fn a_word_that_is_used_twice_is_the_later_one() {
        let words = vocabulary(&[
            ("commands.keys.cmd_push", "go"),
            ("commands.keys.cmd_pull", "go"),
        ]);
        assert_eq!(verb(&words, "go"), Some(Verb::Push));
    }

    #[test]
    fn every_instruction_is_there_once_and_can_be_typed() {
        let verbs: HashSet<Verb> = ALL.iter().map(|instruction| instruction.verb).collect();
        assert_eq!(verbs.len(), ALL.len());
        let words = vocabulary(&[]);
        for (instruction, word) in words.listed() {
            assert_eq!(verb(&words, word), Some(instruction.verb), "{word}");
        }
        assert_eq!(words.listed().count(), ALL.len());
    }
}
