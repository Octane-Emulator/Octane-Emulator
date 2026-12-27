//! What pets can be taught, and in what words they are asked for it.

use std::collections::BTreeMap;

/// Writes the tricks out as one table, so that a number cannot be told apart from its trick.
macro_rules! tricks {
    ($($(#[$doc:meta])+ $name:ident = $number:literal;)+) => {
        /// Something a pet can be told to do.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum Trick {
            $($(#[$doc])+ $name,)+
        }

        impl Trick {
            /// Every trick.
            pub const ALL: &[Self] = &[$(Self::$name),+];

            /// The number the hotel and the client know it by.
            #[must_use]
            pub const fn number(self) -> i32 {
                match self {
                    $(Self::$name => $number,)+
                }
            }

            /// The trick with this number, if there is one.
            #[must_use]
            pub const fn from_number(number: i32) -> Option<Self> {
                match number {
                    $($number => Some(Self::$name),)+
                    _ => None,
                }
            }
        }
    };
}

tricks! {
    /// To stop whatever it is doing, and go where it likes.
    Free = 0;
    /// To sit down for a moment.
    Sit = 1;
    /// To lie down for a moment.
    Down = 2;
    /// To come to whoever says so.
    Here = 3;
    /// To beg.
    Beg = 4;
    /// To play dead.
    PlayDead = 5;
    /// To stay where it is, for two minutes.
    Stay = 6;
    /// To walk behind whoever says so.
    Follow = 7;
    /// To stand still.
    Stand = 8;
    /// To jump.
    Jump = 9;
    /// To say how it feels, and to talk again if it was told to be silent.
    Speak = 10;
    /// To play with a toy, or by itself if there is none.
    Play = 11;
    /// To say nothing of its own accord.
    Silent = 12;
    /// To go to sleep.
    Nest = 13;
    /// To drink.
    Drink = 14;
    /// To walk behind whoever says so, to their left.
    FollowLeft = 15;
    /// To walk behind whoever says so, to their right.
    FollowRight = 16;
    /// To play football. There is none yet.
    PlayFootball = 17;
    /// To be in front of whoever says so.
    Teleport = 18;
    /// To jump about.
    Bounce = 19;
    /// To lie flat.
    Flatten = 20;
    /// To dance.
    Dance = 21;
    /// To turn round once.
    Spin = 22;
    /// To switch something. It only looks pleased.
    Switch = 23;
    /// To take a step.
    MoveForward = 24;
    /// To turn left.
    TurnLeft = 25;
    /// To turn right.
    TurnRight = 26;
    /// To relax.
    Relax = 27;
    /// To croak.
    Croak = 28;
    /// To go into the water.
    Dip = 29;
    /// To wave.
    Wave = 30;
    /// To dance a mambo.
    Mambo = 31;
    /// To jump high.
    HighJump = 32;
    /// To dance like a chicken.
    ChickenDance = 33;
    /// To jump three times.
    TripleJump = 34;
    /// To spread its wings.
    SpreadWings = 35;
    /// To breathe fire.
    BreatheFire = 36;
    /// To hang from the tree it is in, or to go to one.
    Hang = 37;
    /// To light a torch.
    Torch = 38;
    /// To swing in the tree it is in, or to go to one.
    Swing = 40;
    /// To roll over.
    Roll = 41;
    /// To make a ring of fire, hanging from a tree.
    RingOfFire = 42;
    /// To eat.
    Eat = 43;
    /// To wag its tail.
    WagTail = 44;
    /// To count. It only looks pleased.
    Count = 45;
    /// To breed. There is no breeding yet.
    Breed = 46;
}

/// A trick as a kind of animal learns it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Teaching {
    /// Which [trick](Trick) it is, by its number. A hotel may list some that are none.
    pub number: i32,
    /// The word for it.
    pub word: String,
    /// The level a pet has to have for it.
    pub level: i32,
    /// How much it learns from doing it.
    pub experience: i32,
    /// How much of its happiness it costs.
    pub happiness: i32,
    /// How much of its energy it costs.
    pub energy: i32,
}

/// How many words of their own somebody may have.
const MOST_WORDS: usize = 100;

/// How long one of them may be, as the client counts it.
const LONGEST_WORD: usize = 50;

/// Somebody's own words for tricks, which they may use besides the hotel's.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Words(BTreeMap<i32, String>);

impl Words {
    /// Reads words as the client sends them: a line for each, with the number of the trick, an equals
    /// sign and the word. A line that is something else is passed over.
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut words = BTreeMap::new();
        for line in text.split('\n').take(MOST_WORDS) {
            let Some((number, word)) = line.split_once('=') else {
                continue;
            };
            let word = spaced(word);
            let is_word = (1..=LONGEST_WORD).contains(&word.encode_utf16().count());
            if let Ok(number) = number.parse()
                && is_word
            {
                words.insert(number, word);
            }
        }
        Self(words)
    }

    /// Whether somebody with these words asks for a trick by saying this.
    pub(super) fn are_for(&self, teaching: &Teaching, said: &str) -> bool {
        let is_said = |word: &str| word.to_lowercase() == said.to_lowercase();
        is_said(&teaching.word)
            || self
                .0
                .get(&teaching.number)
                .is_some_and(|word| is_said(word))
    }
}

/// A text with one space wherever there are any.
pub(super) fn spaced(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::{Teaching, Trick, Words};

    fn teaching(number: i32, word: &str) -> Teaching {
        Teaching {
            number,
            word: word.to_owned(),
            level: 1,
            experience: 0,
            happiness: 0,
            energy: 0,
        }
    }

    #[test]
    fn a_trick_is_known_by_its_number() {
        for &trick in Trick::ALL {
            assert_eq!(Trick::from_number(trick.number()), Some(trick));
        }
        assert_eq!(Trick::from_number(39), None);
    }

    #[test]
    fn people_have_their_own_words() {
        let words = Words::parse("1= siediti  ora \n2=\nx=y\n=z\nno\n9=salta");
        let sit = teaching(1, "sit");
        assert!(words.are_for(&sit, "Siediti ora") && words.are_for(&sit, "SIT"));
        assert!(!words.are_for(&sit, "salta"));
        assert!(words.are_for(&teaching(9, "jump"), "salta"));
        assert_eq!(Words::parse("nothing"), Words::default());
        assert_eq!(
            Words::parse(&format!("1={}", "a".repeat(51))),
            Words::default()
        );
    }
}
