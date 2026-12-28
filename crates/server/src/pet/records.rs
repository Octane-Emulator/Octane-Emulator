//! What the hotel asks of its database about pets that come and go: plants, young ones, and those that retire.

use polaris_game::room::pet::{Litter, Lodging, MonsterPlant};
use polaris_game::{Pet, PetId};

use super::Fauna;
use crate::furniture::StoredItem;
use crate::purse::{Booked, Booking};
use crate::store::StoreError;

/// A seed that is about to be a plant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planting {
    /// The seed.
    pub seed: i32,
    /// Whose it is.
    pub owner: i32,
    /// What grows from it.
    pub plant: MonsterPlant,
    /// What time it is, in seconds since 1970.
    pub now: i64,
}

/// A piece of furniture that somebody is to have who did not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Yield {
    /// Who.
    pub user: i32,
    /// Its number in the catalogue.
    pub article: i32,
    /// Its state.
    pub state: String,
}

/// What became of having a pet retire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Farewell {
    /// It is gone, and this was paid for it, if anything.
    Gone(Option<Booked>),
    /// Its owner has not got that much.
    TooDear,
    /// There is no such pet of theirs that is in no room.
    Unknown,
}

/// What the hotel asks about pets that come and go.
pub trait NurseryRecords {
    /// Has a plant grow from a seed, which is gone then. It is in no room yet. `None` when there is no such seed of
    /// theirs.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn plant_seed(&self, planting: &Planting, fauna: &Fauna) -> Result<Option<Pet>, StoreError>;

    /// Gives people these pieces of furniture, in this order.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn harvest(&self, yields: &[Yield]) -> Result<Vec<StoredItem>, StoreError>;

    /// Has a dead plant that was in a room be gone, and this piece of furniture be where it was, if there is to be one.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn compost(
        &self,
        room: i32,
        plant: &Lodging,
        article: Option<i32>,
    ) -> Result<Option<StoredItem>, StoreError>;

    /// Has a young pet come out of a nest, which is gone then. It is in no room yet. `None` when the nest is gone
    /// already.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn deliver(&self, litter: &Litter, fauna: &Fauna, now: i64) -> Result<Option<Pet>, StoreError>;

    /// Has a pet of somebody be gone for good, for this much.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when it is not done.
    fn retire(
        &self,
        user: i32,
        pet: PetId,
        price: Option<&Booking>,
    ) -> Result<Farewell, StoreError>;
}
