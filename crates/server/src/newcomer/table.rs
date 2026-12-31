//! People who are new, in the database.

use mysql::TxOpts;

use super::records::NewcomerRecords;
use super::{Starter, StarterGift, Tour};
use crate::reception::table::furnish;
use crate::store::{MySqlStore, StoreError};

/// Finds a room of somebody's.
const ANY_ROOM: &str = "SELECT id FROM rooms WHERE owner_id = ? LIMIT 1";

impl NewcomerRecords for MySqlStore {
    fn starter_gifts(&self) -> Result<Vec<StarterGift>, StoreError> {
        let rows: Vec<(bool, String, String)> = self.conn()?.exec(
            "SELECT type = 'room', value, image FROM nux_gifts ORDER BY id",
            (),
        )?;
        let gift = |(is_room, value, picture)| StarterGift {
            what: if is_room {
                Starter::Room(value)
            } else {
                Starter::Piece(value)
            },
            picture,
        };
        Ok(rows.into_iter().map(gift).collect())
    }

    fn claim_starter_gift(&self, user: i32) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let claimed = conn.exec_iter(
            "UPDATE users_settings SET nux_reward = 1 WHERE user_id = ? AND nux_reward = 0 LIMIT 1",
            (user,),
        )?;
        Ok(claimed.affected_rows() == 1)
    }

    fn return_starter_gift(&self, user: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users_settings SET nux_reward = 0 WHERE user_id = ? LIMIT 1",
            (user,),
        )?)
    }

    fn toured(&self, user: i32, tour: Tour) -> Result<(), StoreError> {
        let is_over = if tour.is_over { "1" } else { "0" };
        Ok(self.conn()?.exec_drop(
            "UPDATE users_settings SET nux = ?, nux_step = ?, nux_reward = GREATEST(nux_reward, ?) \
             WHERE user_id = ? LIMIT 1",
            (is_over, tour.unfinished(), tour.is_rewarded, user),
        )?)
    }

    fn has_yet_to_begin(&self, user: i32, is_new: bool) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        if is_new {
            conn.exec_drop(
                "INSERT IGNORE INTO users_first_login_setup (user_id, completed) \
                 SELECT id, home_room > 0 OR EXISTS (SELECT 1 FROM rooms WHERE owner_id = users.id) \
                 FROM users WHERE id = ?",
                (user,),
            )?;
        }
        let waits: Option<i32> = conn.exec_first(
            "SELECT 1 FROM users_first_login_setup WHERE user_id = ? AND completed = 0 LIMIT 1",
            (user,),
        )?;
        Ok(waits.is_some())
    }

    fn begin(&self, user: i32, name: &str, template: i32) -> Result<Option<i32>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let answered = work
            .exec_iter(
                "UPDATE users_first_login_setup SET completed = 1 \
                 WHERE user_id = ? AND completed = 0",
                (user,),
            )?
            .affected_rows();
        if answered == 0 {
            return Ok(None);
        }
        let has_room: Option<i32> = work.exec_first(ANY_ROOM, (user,))?;
        let room = if template > 0 && has_room.is_none() {
            furnish(&mut work, template, name, user)?
        } else {
            None
        };
        work.commit()?;
        Ok(room)
    }

    fn address_of(&self, user: i32) -> Result<(String, bool), StoreError> {
        let found: Option<(Option<String>, bool)> = self.conn()?.exec_first(
            "SELECT mail, mail_verified = '1' FROM users WHERE id = ?",
            (user,),
        )?;
        let (address, is_verified) = found.unwrap_or_default();
        Ok((address.unwrap_or_default(), is_verified))
    }

    fn take_address(&self, user: i32, address: &str) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let other: Option<i32> = conn.exec_first(
            "SELECT id FROM users WHERE mail = ? AND id <> ? LIMIT 1",
            (address, user),
        )?;
        if other.is_some() {
            return Ok(false);
        }
        conn.exec_drop(
            "UPDATE users SET mail = ?, mail_verified = '0' WHERE id = ? LIMIT 1",
            (address, user),
        )?;
        Ok(true)
    }
}
