//! Pets that come and go, as they are kept without a database.

use polaris_game::room::pet::{Litter, Lodging, Looks};
use polaris_game::{Pet, PetId};
use polaris_server::furniture::StoredItem;
use polaris_server::pet::Fauna;
use polaris_server::pet::records::{Farewell, NurseryRecords, Planting, Yield};
use polaris_server::purse::Booking;
use polaris_server::sample;
use polaris_server::store::StoreError;

use crate::memory::{Memory, Tables};

const PLANT: i32 = 16;

fn stock(tables: &mut Tables, user: i32, article: i32, state: &str) -> StoredItem {
    let last = tables.furniture.keys().max().copied().unwrap_or(0);
    let mut item = sample::stored(last + 1, user);
    item.article = article;
    item.place.room = 0;
    state.clone_into(&mut item.state);
    tables.furniture.insert(item.id, item.clone());
    item
}

fn newborn(tables: &mut Tables, pet: Pet) -> Pet {
    tables.shelter(pet.clone(), 0, 0, 0);
    pet
}

impl NurseryRecords for Memory {
    fn plant_seed(&self, planting: &Planting, fauna: &Fauna) -> Result<Option<Pet>, StoreError> {
        let mut tables = self.tables()?;
        if tables.furniture.remove(&planting.seed).is_none() {
            return Ok(None);
        }
        let id = i32::try_from(tables.pets.len()).unwrap() + 100;
        let pet = Pet {
            name: planting.plant.name(),
            species: fauna.species(PLANT),
            breed: 0,
            colour: String::new(),
            looks: Looks::Plant(planting.plant),
            born: planting.now,
            ..sample::pet(id, planting.owner)
        };
        Ok(Some(newborn(&mut tables, pet)))
    }

    fn harvest(&self, yields: &[Yield]) -> Result<Vec<StoredItem>, StoreError> {
        let mut tables = self.tables()?;
        let all = yields.iter();
        Ok(all
            .map(|one| stock(&mut tables, one.user, one.article, &one.state))
            .collect())
    }

    fn compost(
        &self,
        room: i32,
        plant: &Lodging,
        article: Option<i32>,
    ) -> Result<Option<StoredItem>, StoreError> {
        let mut tables = self.tables()?;
        tables.pets.remove(&plant.pet.id);
        Ok(article.map(|article| {
            let mut item = stock(&mut tables, plant.pet.owner.id, article, "");
            item.place.room = room;
            item.place.x = plant.position.x.into();
            item.place.y = plant.position.y.into();
            tables.furniture.insert(item.id, item.clone());
            item
        }))
    }

    fn deliver(&self, litter: &Litter, fauna: &Fauna, now: i64) -> Result<Option<Pet>, StoreError> {
        let mut tables = self.tables()?;
        if tables.furniture.remove(&litter.nest.get()).is_none() {
            return Ok(None);
        }
        let id = i32::try_from(tables.pets.len()).unwrap() + 100;
        let pet = Pet {
            name: litter.name.clone(),
            species: fauna.species(litter.species),
            breed: litter.breed,
            born: now,
            ..sample::pet(id, litter.user)
        };
        Ok(Some(newborn(&mut tables, pet)))
    }

    fn retire(
        &self,
        user: i32,
        pet: PetId,
        price: Option<&Booking>,
    ) -> Result<Farewell, StoreError> {
        let mut tables = self.tables()?;
        let is_theirs =
            |(room, lodging): &(i32, Lodging)| *room == 0 && lodging.pet.owner.id == user;
        if !tables.pets.get(&pet).is_some_and(is_theirs) {
            return Ok(Farewell::Unknown);
        }
        let mut paid = None;
        if let Some(price) = price {
            paid = tables.book_money(std::slice::from_ref(price)).first();
            if paid.is_none() {
                return Ok(Farewell::TooDear);
            }
        }
        tables.pets.remove(&pet);
        Ok(Farewell::Gone(paid))
    }
}
