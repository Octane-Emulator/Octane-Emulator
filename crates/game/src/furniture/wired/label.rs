//! A note over a piece of furniture, for whoever builds with wired or for everybody.

use super::letters::cut;

/// What is on a label, and who reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    /// What it says.
    pub text: String,
    /// Its colour, by the client's number.
    pub colour: i32,
    /// Whether everybody reads it, and not only those who may look into boxes.
    pub is_for_all: bool,
    /// Whether it is open all the time, which only one for everybody can be.
    pub stays_open: bool,
}

/// The colours there are for one, by the client's numbers.
const COLOURS: [i32; 8] = [
    4_278_912, 2_651_759, 4_157_508, 8_416_562, 8_409_402, 8_404_554, 6_834_048, 5_592_405,
];

/// The number of those who read one that is for everybody.
const EVERYBODY: i32 = 0;
/// The number of those who read any other.
const BUILDERS: i32 = 1;

impl Label {
    /// How long one can be, in the client's units.
    const LONGEST: usize = 1_000;

    /// The colour of one that nobody has given any.
    const USUAL: i32 = COLOURS[0];

    /// As much of a text as a label can have on it.
    #[must_use]
    pub fn typed(text: &str) -> String {
        let text = text.replace("\r\n", "\n").replace(['\r'], "\n");
        let text = text.replace('\t', " ");
        let is_seen = |letter: &char| *letter == '\n' || !letter.is_control();
        let text: String = text.chars().filter(is_seen).collect();
        cut(&text, Self::LONGEST)
    }

    /// The same label in this colour and for these people, by the client's numbers.
    #[must_use]
    pub fn set(self, colour: i32, readers: i32, stays_open: bool) -> Self {
        let is_for_all = readers == EVERYBODY;
        Self {
            colour: if COLOURS.contains(&colour) {
                colour
            } else {
                Self::USUAL
            },
            is_for_all,
            stays_open: stays_open && is_for_all,
            ..self
        }
    }

    /// Who reads it, by the client's number.
    #[must_use]
    pub const fn readers(&self) -> i32 {
        if self.is_for_all { EVERYBODY } else { BUILDERS }
    }
}

impl Default for Label {
    fn default() -> Self {
        Self {
            text: String::new(),
            colour: Self::USUAL,
            is_for_all: false,
            stays_open: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Label;

    #[test]
    fn a_label_has_lines_and_nothing_else_that_cannot_be_seen() {
        assert_eq!(Label::typed("a\r\nb\rc\td\u{7}\u{85}e"), "a\nb\nc de");
        assert_eq!(Label::typed(&"a".repeat(1_001)).len(), 1_000);
    }

    #[test]
    fn only_one_that_everybody_reads_stays_open() {
        let set = |colour, readers| Label::default().set(colour, readers, true);
        assert!(set(2_651_759, 0).stays_open);
        assert!(!set(2_651_759, 1).stays_open);
        assert_eq!(set(12, 7).colour, Label::default().colour);
        assert_eq!(set(12, 7).readers(), 1);
    }
}
