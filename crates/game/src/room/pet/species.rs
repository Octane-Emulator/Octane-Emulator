//! What sets one kind of animal apart from another.

use std::collections::{BTreeMap, HashSet};

use super::speech::Vocal;
use super::trick::{Teaching, Words, spaced};
use crate::furniture::PetFixture;
use crate::room::chance::Chance;
use crate::walking::Status;

/// The numbers of the two animals that count for something of their own besides.
pub(super) const GNOME: i32 = 26;
pub(super) const LEPRECHAUN: i32 = 27;

/// A kind of animal: what it can learn, what it says, and what it has a use for.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Species {
    /// Its number, by which the client finds the drawing.
    pub number: i32,
    /// What it can learn. Of two tricks with the same word, a pet does the first it can.
    pub tricks: Vec<Teaching>,
    /// What it is seen doing in some moods.
    pub moods: Moods,
    /// What it says, for some of the things there are to say. For the others it has the words every
    /// animal has.
    pub vocals: BTreeMap<Vocal, Vec<String>>,
    /// The furniture it has a use for.
    pub uses: Uses,
    /// Whether it can swim.
    pub swims: bool,
}

/// What an animal is seen doing, one of them at a time.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Moods {
    /// When it is happy.
    pub happy: Vec<Status>,
    /// When it is sad.
    pub sad: Vec<Status>,
    /// Every now and then.
    pub any: Vec<Status>,
}

/// The furniture an animal has a use for, by its numbers in the catalogue. Where nothing is said of
/// something, any of its kind will do.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Uses {
    /// What it sleeps in.
    pub nests: Option<HashSet<i32>>,
    /// What it eats.
    pub food: Option<HashSet<i32>>,
    /// What it drinks.
    pub drinks: Option<HashSet<i32>>,
    /// What it plays with, jumps on and hangs from.
    pub toys: Option<HashSet<i32>>,
}

impl Species {
    /// The number of dragons, who alone can hang from a tree.
    const DRAGON: i32 = 12;

    /// Whether it has a use for a piece of furniture: one of this kind, with this number.
    pub(super) fn has_use_for(&self, fixture: PetFixture, definition: i32) -> bool {
        let which = match fixture {
            PetFixture::Nest => &self.uses.nests,
            PetFixture::Food => &self.uses.food,
            PetFixture::Drink => &self.uses.drinks,
            PetFixture::Toy | PetFixture::Trampoline => &self.uses.toys,
            PetFixture::Tree if self.number == Self::DRAGON => &None,
            PetFixture::Tree => return false,
        };
        which
            .as_ref()
            .is_none_or(|these| these.contains(&definition))
    }

    /// Something it says for this.
    pub(super) fn vocal(&self, vocal: Vocal, chance: &mut Chance) -> String {
        self.vocals
            .get(&vocal)
            .and_then(|lines| chance.pick(lines))
            .map_or_else(|| vocal.common().to_owned(), Clone::clone)
    }

    /// The trick a pet of some level is asked for with these words. If there are several it does the
    /// first it has come far enough for, and if there is none the first of all is given.
    #[must_use]
    pub fn trick(&self, said: &str, words: &Words, level: i32) -> Option<&Teaching> {
        let said = spaced(said);
        let mut asked = self
            .tricks
            .iter()
            .filter(|teaching| words.are_for(teaching, &said));
        let first = asked.clone().next();
        asked.find(|teaching| teaching.level <= level).or(first)
    }
}
