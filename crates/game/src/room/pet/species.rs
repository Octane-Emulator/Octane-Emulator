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
    /// What it is called, which the names of the nests for it have in them.
    pub name: String,
    /// What two of them can have, if they can have any.
    pub young: Option<Young>,
}

/// What two animals of a kind can have.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Young {
    /// What kind of animal it is, by its number.
    pub species: i32,
    /// The breeds that count as rare to some degree, from one for the commonest to four: how rare, and which.
    pub breeds: Vec<(i32, i32)>,
}

impl Young {
    /// How rare one of a breed is, from nought for the rarest. One nobody knows is commoner than any.
    pub(super) fn rarity(&self, breed: i32) -> i32 {
        let known = self.breeds.iter().find(|&&(_, known)| known == breed);
        4_i32.saturating_sub(known.map_or(0, |&(rarity, _)| rarity))
    }

    /// The breeds that are as rare as this.
    pub(super) fn as_rare_as(&self, rarity: i32) -> impl Iterator<Item = i32> + Clone {
        let breeds = self
            .breeds
            .iter()
            .filter(move |&&(known, _)| known == rarity);
        breeds.map(|&(_, breed)| breed)
    }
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
    /// The number of dragons, who alone hang from a tree once they are in it.
    const DRAGON: i32 = 12;

    /// Whether it has a use for a piece of furniture: one of this kind, with this number.
    pub(in crate::room) fn has_use_for(&self, fixture: PetFixture, definition: i32) -> bool {
        let which = match fixture {
            PetFixture::Nest => &self.uses.nests,
            PetFixture::Food => &self.uses.food,
            PetFixture::Drink => &self.uses.drinks,
            PetFixture::Toy | PetFixture::Trampoline => &self.uses.toys,
            PetFixture::Tree if self.number == Self::DRAGON => &None,
            PetFixture::Tree => return false,
            // What is in one is the nest's to say, not the animal's.
            PetFixture::Breeding => &None,
        };
        which
            .as_ref()
            .is_none_or(|these| these.contains(&definition))
    }

    /// Whether it goes to a piece of furniture of this kind, with this number. Any animal goes to a tree and can be told
    /// to hang there, as long as no toys are said to be for some animals only: then the emulator takes a tree for one.
    pub(in crate::room) fn goes_to(&self, fixture: PetFixture, definition: i32) -> bool {
        match fixture {
            PetFixture::Tree => self.has_use_for(PetFixture::Toy, definition),
            _ => self.has_use_for(fixture, definition),
        }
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
