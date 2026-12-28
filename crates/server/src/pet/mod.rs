//! The hotel's side of its pets: whose they are, what they may be called, and how they are kept in
//! the database.
//!
//! What a pet does is [the room's](polaris_game::room::pet), for as long as the room is open. Like a
//! bot, a pet is always in exactly one place: in a room, or with its owner.

pub mod packet;

pub(crate) mod attire;
mod fauna;
mod nursery;
mod parcel;
pub mod records;
mod seedling;
pub(crate) mod table;

use std::ops::RangeInclusive;

use polaris_game::PetId;
use polaris_game::room::pet::Temper;
use polaris_game::room::pet::packet::NameFault;

pub use fauna::{Breed, Fauna};
pub use parcel::{Newborn, Unpacking};
pub use seedling::sprouting;

/// The hotel's rules for pets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PetCare {
    /// How many there may be in a room.
    pub per_room: usize,
    /// How many somebody may keep who takes one of theirs out of a room.
    pub per_person: usize,
    /// How long a name may be, in the client's way of counting.
    pub name_length: RangeInclusive<usize>,
    /// How many days somebody has to have had an account who scratches one.
    pub days_until_trusted: i32,
    /// Whether they listen only to their owners.
    pub obey_owner_only: bool,
    /// How willing they are.
    pub temper: Temper,
    /// What it costs to have one retire, if any may.
    pub retirement: Option<i32>,
    /// The seeds that come of two plants, by their numbers in the catalogue: common ones, and rare ones. Where
    /// there is no such piece they are found by their names.
    pub seeds: [i32; 2],
}

impl PetCare {
    /// What there is against a name for a pet, if anything. `censor` takes out of it what the hotel
    /// does not want to read.
    ///
    /// # Errors
    ///
    /// [`NameFault`], which says what.
    pub fn check_name(
        &self,
        name: &str,
        censor: impl FnOnce(&str) -> String,
    ) -> Result<(), NameFault> {
        let length = name.encode_utf16().count();
        if length < *self.name_length.start() {
            Err(NameFault::TooShort)
        } else if length > *self.name_length.end() {
            Err(NameFault::TooLong)
        } else if !name.chars().all(char::is_alphanumeric) {
            Err(NameFault::BadCharacters)
        } else if censor(name) != name {
            Err(NameFault::Unseemly)
        } else {
            Ok(())
        }
    }
}

/// A pet that is in some room, for its owner to find it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Whereabouts {
    /// Which pet.
    pub pet: PetId,
    /// What it is called.
    pub name: String,
    /// What kind of animal it is, by its number.
    pub species: i32,
    /// Its breed, by the client's number.
    pub breed: i32,
    /// Its colour.
    pub colour: String,
    /// Which room it is in.
    pub room: i32,
    /// What that is called.
    pub room_name: String,
}

#[cfg(test)]
mod tests {
    use polaris_game::room::pet::packet::NameFault;

    use crate::House;

    #[test]
    fn a_pet_does_not_go_by_every_name() {
        let care = House::default().pets;
        let check = |name: &str| care.check_name(name, |name| name.replace("darn", "bobba"));
        assert_eq!(check("Re"), Err(NameFault::TooShort));
        assert_eq!(check("Rexy"), Ok(()));
        assert_eq!(check("Ünïcorn日本15"), Ok(()));
        assert_eq!(check("AsLongAsItGets1"), Ok(()));
        assert_eq!(check("AsLongAsItGets12"), Err(NameFault::TooLong));
        for name in ["Bella Boo", "Bella-Boo", "Bella!", "   "] {
            assert_eq!(check(name), Err(NameFault::BadCharacters), "{name:?}");
        }
        assert_eq!(check("Goshdarnit"), Err(NameFault::Unseemly));
    }
}
