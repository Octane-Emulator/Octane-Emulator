//! Pets: animals people keep, which roam about their rooms and do as they are told, or not.
//!
//! A [`Pet`] is what the hotel knows of one, wherever it is. In a room it has a unit like anybody
//! else's, but unlike a [bot](super::bot) it has a life of its own: it grows hungry, thirsty and
//! tired, and does something about it. It goes to a bowl to eat, sleeps in a nest, plays with a toy
//! when it is bored, and says what it feels like.
//!
//! # Being told things
//!
//! Whoever says a pet's name and then the word for one of its [tricks](Trick) has it do that. Each
//! [`Species`] knows its own, and a pet has to have come to the level a trick needs. Even then it may
//! be too tired, too sad or not in the mood. Doing as it is told makes it more experienced.
//!
//! # Who may do what
//!
//! Whoever runs the room puts their pets down there, and others do where the room allows it. Theirs go
//! home with them. Somebody with rights moves any pet about and takes it out; it then goes back to its
//! owner.
//!
//! # What waits
//!
//! They do not swim yet, and nothing but a nest is for them alone to walk on.

pub mod packet;

mod attire;
mod breeding;
mod companion;
mod fixture;
mod footballing;
mod gardening;
mod keeping;
mod living;
mod monster;
mod obeying;
mod odds;
mod performing;
mod riding;
mod species;
mod speech;
mod trick;

use std::fmt;
use std::sync::Arc;

pub use attire::{Attire, Grooming};
pub use breeding::{NestOrder, Wish};
pub use gardening::{Courting, Gardening, Seeds};
pub use monster::{BODIES, GROWN, GROWS_FOR, HUES, LIVES_FOR, MonsterPlant};
pub use odds::chances;
pub use species::{Moods, Species, Uses, Young};
pub use speech::Vocal;
pub use trick::{Teaching, Trick, Words};

pub(super) use breeding::Couple;
pub(super) use companion::Companion;
pub(super) use fixture::is_filled;
pub(super) use gardening::Courtship;

use super::clock::seconds;
use super::rights::Licence;
use super::visitor::VisitId;
use crate::floor::{Direction, Position};
use crate::furniture::{ItemId, Owner};

/// How much experience takes a pet from each level to the next.
const THRESHOLDS: [i32; 19] = [
    100, 200, 400, 600, 900, 1_300, 1_800, 2_400, 3_200, 4_300, 5_700, 7_600, 10_100, 13_300,
    17_500, 23_000, 30_200, 39_600, 51_900,
];

/// The highest level there is.
pub const TOP_LEVEL: i32 = 20;

/// How hungry, thirsty and happy a pet can be at most.
const FULL: i32 = 100;

/// How many cycles go by until every pet is written down again: five minutes. What has happened to them
/// in between is written down as it happens, and this is for what they feel like.
pub(super) const WRITE_DOWN_EVERY: u32 = seconds(300);

/// A pet, by its number in the hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PetId(i32);

impl PetId {
    /// The pet with this number.
    #[must_use]
    pub const fn new(id: i32) -> Self {
        Self(id)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }
}

impl fmt::Display for PetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A pet, wherever it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pet {
    /// Which one it is.
    pub id: PetId,
    /// What it is called.
    pub name: String,
    /// Whose it is.
    pub owner: Owner,
    /// What kind of animal it is.
    pub species: Arc<Species>,
    /// Its breed, by the client's number.
    pub breed: i32,
    /// Its colour, as the client writes it: six figures.
    pub colour: String,
    /// What there is to its looks besides.
    pub looks: Looks,
    /// How it feels.
    pub needs: Needs,
    /// How much it has learnt.
    pub experience: i32,
    /// How many times it has been scratched.
    pub respect: i32,
    /// When it came to the hotel, in seconds since 1970.
    pub born: i64,
}

impl Pet {
    /// How far it has come, from one to [`TOP_LEVEL`].
    #[must_use]
    pub fn level(&self) -> i32 {
        let reached = THRESHOLDS
            .iter()
            .take_while(|&&threshold| threshold <= self.experience)
            .count();
        i32::try_from(reached).map_or(TOP_LEVEL, |reached| reached + 1)
    }

    /// How much experience its next level takes, or how much it has if there is none.
    #[must_use]
    pub fn goal(&self) -> i32 {
        THRESHOLDS
            .into_iter()
            .find(|&threshold| threshold > self.experience)
            .unwrap_or(self.experience)
    }

    /// How rested it can be.
    #[must_use]
    pub fn vigour(&self) -> i32 {
        FULL * self.level()
    }

    /// How many whole days it has been in the hotel at some time.
    #[must_use]
    pub fn days(&self, now: i64) -> i32 {
        const SECONDS_IN_A_DAY: i64 = 86_400;
        let days = now
            .saturating_sub(self.born)
            .max(0)
            .div_euclid(SECONDS_IN_A_DAY);
        i32::try_from(days).unwrap_or(i32::MAX)
    }

    /// Has it learn something, and says whether that takes it to its next level. What is over is
    /// lost.
    fn learn(&mut self, experience: i32) -> bool {
        let goal = self.goal();
        let is_grown = self.level() >= TOP_LEVEL;
        self.experience = self.experience.saturating_add(experience);
        let has_grown = !is_grown && self.experience >= goal;
        if has_grown {
            self.experience = goal;
        }
        has_grown
    }

    fn cheer(&mut self, by: i32) {
        self.needs.happiness = self.needs.happiness.saturating_add(by).clamp(0, FULL);
    }

    fn rest(&mut self, by: i32) {
        self.needs.energy = self.needs.energy.saturating_add(by).clamp(0, self.vigour());
    }

    fn hunger(&mut self, by: i32) {
        self.needs.hunger = self.needs.hunger.saturating_add(by).clamp(0, FULL);
    }

    fn thirst(&mut self, by: i32) {
        self.needs.thirst = self.needs.thirst.saturating_add(by).clamp(0, FULL);
    }
}

/// What there is to the looks of some animals besides breed and colour.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Looks {
    /// Nothing.
    #[default]
    Plain,
    /// A horse with its mane.
    Horse(Horse),
    /// Somebody small with clothes on, which the client reads as one text.
    Gnome(String),
    /// A plant, which its looks give its name.
    Plant(MonsterPlant),
}

/// How a horse is done up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Horse {
    /// How its mane and tail are cut, by the client's number.
    pub mane: i32,
    /// Their colour, by the client's number.
    pub mane_colour: i32,
    /// The saddle on it.
    pub saddle: Option<Saddle>,
    /// Whether anybody may ride it, and not only its owner.
    pub is_for_all: bool,
}

/// A saddle as the client draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saddle {
    /// What it is as furniture, by its number in the catalogue, or 0 if nobody knows any more.
    pub article: i32,
    /// Which one it is.
    pub part: i32,
    /// The colours it comes in.
    pub palette: i32,
    /// The effect of somebody sitting in it.
    pub effect: i32,
}

/// How a pet feels. Each goes from nothing to a hundred, but energy, which goes higher with its level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Needs {
    /// How happy it is.
    pub happiness: i32,
    /// How rested it is.
    pub energy: i32,
    /// How hungry it is.
    pub hunger: i32,
    /// How thirsty it is.
    pub thirst: i32,
}

impl Default for Needs {
    fn default() -> Self {
        Self {
            happiness: FULL,
            energy: FULL,
            hunger: 0,
            thirst: 0,
        }
    }
}

/// A pet in a room, and where in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Lodging {
    /// The pet.
    pub pet: Pet,
    /// The square it is on.
    pub position: Position,
    /// How high it stands.
    pub height: f64,
    /// Which way it faces.
    pub facing: Direction,
}

/// What holds for the pets of a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetRules {
    /// How many there may be in the room.
    pub limit: usize,
    /// Whether people may bring theirs who do not run the room.
    pub welcomes_all: bool,
    /// Whether they listen only to their owners.
    pub obey_owner_only: bool,
    /// Whether none of them says anything.
    pub are_silent: bool,
    /// How willing they are.
    pub temper: Temper,
}

impl Default for PetRules {
    fn default() -> Self {
        Self {
            limit: 10,
            welcomes_all: false,
            obey_owner_only: false,
            are_silent: false,
            temper: Temper::default(),
        }
    }
}

/// How willing pets are to do as they are told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Temper {
    /// How many cycles one takes before it does something again.
    pub pause: u32,
    /// How many times in a row it does the same.
    pub repeats: u32,
    /// After how many cycles it has forgotten what that was.
    pub forgets_after: u32,
    /// How rested it has to be.
    pub energy: i32,
    /// How happy it has to be.
    pub happiness: i32,
    /// Of a hundred times, how many it does what it has only just learnt.
    pub obeys: i32,
}

impl Default for Temper {
    fn default() -> Self {
        Self {
            pause: seconds(1),
            repeats: 3,
            forgets_after: seconds(10),
            energy: 15,
            happiness: 10,
            obeys: 70,
        }
    }
}

/// Something that happened to a pet, for the hotel to write down or see to.
#[derive(Debug, Clone, PartialEq)]
pub enum PetEntry {
    /// It was put in the room by whom.
    MovedIn(VisitId, Box<Lodging>),
    /// It could not be put in the room by whom, and stays where it was.
    Refused(VisitId, PetId),
    /// Something about it has changed.
    Changed(Box<Lodging>),
    /// It has come to its next level. Its owner is to be told, wherever they are.
    Grew(Box<Lodging>),
    /// It was taken out of the room, or has gone home with its owner, and is back with them.
    MovedOut(Box<Pet>),
    /// It could not be taken out by whom: it is theirs, and they have as many as they may keep.
    Kept(VisitId),
    /// Somebody has walked up to it to scratch it. It waits to hear that they may.
    Reached(VisitId, PetId),
    /// Something that somebody had with them is on it, and used up.
    WornOut(VisitId, ItemId),
    /// This user gets the saddle back that it had on, by its number in the catalogue.
    SaddleOff(i32, i32),
    /// Somebody wants to plant a seed of theirs that is in the room.
    Planted(VisitId, ItemId),
    /// Somebody has made compost of it. It is in the room no longer.
    Composted(VisitId, Box<Lodging>),
    /// Two have bred, and those who had one are to have a seed.
    Sown(Box<[Option<Seedling>; 2]>),
    /// Two have a young one coming, out of a nest that is gone then. The room waits to hear of it.
    Bred(Box<Litter>),
}

/// A seed that somebody is to have of a plant of theirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seedling {
    /// Whose it is.
    pub owner: Owner,
    /// How rare the plant is, which goes with the seed.
    pub rarity: i32,
    /// Whether it is a seed of the rare kind.
    pub is_rare: bool,
}

/// A young one that is to come out of a nest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Litter {
    /// Who has named it, and is to have it.
    pub visit: VisitId,
    /// Which user that is.
    pub user: i32,
    /// The nest.
    pub nest: ItemId,
    /// What that is called in the catalogue.
    pub kind: String,
    /// What it is to be called.
    pub name: String,
    /// What kind of animal it is, by its number.
    pub species: i32,
    /// Its breed.
    pub breed: i32,
    /// How rare that is, from nought for the rarest.
    pub rarity: i32,
    /// What they may do that others may not.
    pub licence: Licence,
}

/// How a pet comes across to whoever asks after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condition {
    /// The pet.
    pub pet: Pet,
    /// What it is doing, in the word the reference implementation has for it, if it is anything.
    pub doing: Option<&'static str>,
    /// Whether it is free to go where it likes.
    pub may_roam: bool,
}

#[cfg(test)]
mod tests {
    use super::{Looks, Needs, Pet, PetId, Species};
    use crate::furniture::Owner;

    fn pet(experience: i32) -> Pet {
        Pet {
            id: PetId::new(1),
            name: "Rex".to_owned(),
            owner: Owner {
                id: 1,
                name: "Ann".into(),
            },
            species: Species::default().into(),
            breed: 0,
            colour: "FFFFFF".to_owned(),
            looks: Looks::Plain,
            needs: Needs::default(),
            experience,
            respect: 0,
            born: 0,
        }
    }

    #[test]
    fn a_level_is_reached_with_the_experience_it_takes() {
        for (experience, level, goal) in [
            (0, 1, 100),
            (99, 1, 100),
            (100, 2, 200),
            (51_899, 19, 51_900),
            (51_900, 20, 51_900),
            (60_000, 20, 60_000),
        ] {
            let pet = pet(experience);
            assert_eq!((pet.level(), pet.goal()), (level, goal), "{experience}");
        }
    }

    #[test]
    fn learning_a_lot_at_once_takes_it_one_level_on() {
        let mut pet = pet(90);
        assert!(!pet.learn(9));
        assert!(pet.learn(5_000));
        assert_eq!((pet.experience, pet.level()), (100, 2));

        pet.experience = 51_900;
        assert!(!pet.learn(10), "there is no level after the last");
        assert_eq!(pet.experience, 51_910);
    }

    #[test]
    fn days_are_whole_ones() {
        let mut pet = pet(0);
        pet.born = 1_000;
        assert_eq!(pet.days(1_000 + 86_399), 0);
        assert_eq!(pet.days(1_000 + 86_400), 1);
        assert_eq!(pet.days(0), 0);
    }
}
