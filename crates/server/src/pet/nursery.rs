//! Pets that come and go, as the database keeps them.

use mysql::TxOpts;
use polaris_game::room::pet::{Litter, Lodging};
use polaris_game::{Pet, PetId};

use super::records::{Farewell, NurseryRecords, Planting, Yield};
use super::{Fauna, table};
use crate::furniture::{StoredItem, table as furniture};
use crate::purse::table::book_within;
use crate::purse::{Booking, Verdict};
use crate::shop::till::id_of;
use crate::store::{MySqlStore, StoreError};

impl NurseryRecords for MySqlStore {
    fn plant_seed(&self, planting: &Planting, fauna: &Fauna) -> Result<Option<Pet>, StoreError> {
        let Planting {
            seed,
            owner,
            plant,
            now,
        } = planting;
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let gone = work
            .exec_iter(
                "DELETE FROM items WHERE id = ? AND user_id = ?",
                (seed, owner),
            )?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(None);
        }
        let id = id_of(&work.exec_iter(
            "INSERT INTO users_pets (user_id, room_id, name, race, type, color, experience, \
                 energy, respect, created) VALUES (?, 0, '', 0, ?, '', 0, 100, 0, ?)",
            (owner, table::MONSTER_PLANT, now),
        )?);
        table::put_plant(&mut work, PetId::new(id), plant, *now)?;
        let planted = table::one(&mut work, id, fauna)?;
        if planted.is_some() {
            work.commit()?;
        } else {
            work.rollback()?;
        }
        Ok(planted)
    }

    fn harvest(&self, yields: &[Yield]) -> Result<Vec<StoredItem>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let mut harvest = Vec::new();
        for Yield {
            user,
            article,
            state,
        } in yields
        {
            let id = id_of(&work.exec_iter(
                "INSERT INTO items (user_id, item_id, extra_data, limited_data) \
                 VALUES (?, ?, ?, '0:0')",
                (user, article, state),
            )?);
            harvest.extend(furniture::one(&mut work, id)?);
        }
        work.commit()?;
        Ok(harvest)
    }

    fn compost(
        &self,
        room: i32,
        plant: &Lodging,
        article: Option<i32>,
    ) -> Result<Option<StoredItem>, StoreError> {
        let owner = plant.pet.owner.id;
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let gone = work
            .exec_iter(
                "DELETE FROM users_pets WHERE id = ? AND user_id = ?",
                (plant.pet.id.get(), owner),
            )?
            .affected_rows();
        let Some(article) = article.filter(|_| gone == 1) else {
            work.commit()?;
            return Ok(None);
        };
        let id = id_of(&work.exec_iter(
            "INSERT INTO items (user_id, room_id, item_id, x, y, z, rot, extra_data, limited_data) \
             VALUES (?, ?, ?, ?, ?, ?, ?, '', '0:0')",
            (
                owner,
                room,
                article,
                plant.position.x,
                plant.position.y,
                plant.height,
                plant.facing.rotation(),
            ),
        )?);
        let compost = furniture::one(&mut work, id)?;
        work.commit()?;
        Ok(compost)
    }

    fn deliver(&self, litter: &Litter, fauna: &Fauna, now: i64) -> Result<Option<Pet>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let gone = work
            .exec_iter("DELETE FROM items WHERE id = ?", (litter.nest.get(),))?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(None);
        }
        let id = id_of(&work.exec_iter(
            "INSERT INTO users_pets (user_id, room_id, name, race, type, color, experience, \
                 energy, respect, created) VALUES (?, 0, ?, ?, ?, 'FFFFFF', 0, 100, 0, ?)",
            (litter.user, &litter.name, litter.breed, litter.species, now),
        )?);
        let young = table::one(&mut work, id, fauna)?;
        if young.is_some() {
            work.commit()?;
        } else {
            work.rollback()?;
        }
        Ok(young)
    }

    fn retire(
        &self,
        user: i32,
        pet: PetId,
        price: Option<&Booking>,
    ) -> Result<Farewell, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let mut paid = None;
        if let Some(price) = price {
            let Verdict::Done(lines) = book_within(&mut work, std::slice::from_ref(price))? else {
                work.rollback()?;
                return Ok(Farewell::TooDear);
            };
            paid = lines.into_iter().next();
        }
        let gone = work
            .exec_iter(
                "DELETE FROM users_pets WHERE id = ? AND user_id = ? AND room_id = 0",
                (pet.get(), user),
            )?
            .affected_rows();
        if gone != 1 {
            work.rollback()?;
            return Ok(Farewell::Unknown);
        }
        work.commit()?;
        Ok(Farewell::Gone(paid))
    }
}
