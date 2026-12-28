//! Looks in the database.

use mysql::TxOpts;
use polaris_game::room::profile::Gender;

use super::Look;
use super::records::LooksRecords;
use crate::store::{MySqlStore, StoreError};

impl LooksRecords for MySqlStore {
    fn wear_look(&self, user: i32, figure: &str, gender: Gender) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET look = ?, gender = ? WHERE id = ?",
            (figure, gender.letter(), user),
        )?)
    }

    fn looks_kept(&self, user: i32) -> Result<Vec<Look>, StoreError> {
        let looks: Vec<(i32, String, String)> = self.conn()?.exec(
            "SELECT slot_id, look, gender FROM users_wardrobe WHERE user_id = ? \
             ORDER BY slot_id, id DESC",
            (user,),
        )?;
        let mut looks: Vec<Look> = looks
            .into_iter()
            .map(|(slot, figure, gender)| Look {
                slot,
                figure,
                gender: if gender == "M" {
                    Gender::Male
                } else {
                    Gender::Female
                },
            })
            .collect();
        // Of two at one place the one that came last counts.
        looks.dedup_by_key(|look| look.slot);
        Ok(looks)
    }

    fn keep_look(&self, user: i32, look: &Look) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut change = conn.transaction(TxOpts::default())?;
        let known: Option<i32> = change.exec_first(
            "SELECT id FROM users_wardrobe WHERE user_id = ? AND slot_id = ? LIMIT 1 FOR UPDATE",
            (user, look.slot),
        )?;
        let query = if known.is_some() {
            "UPDATE users_wardrobe SET look = ?, gender = ? WHERE slot_id = ? AND user_id = ?"
        } else {
            "INSERT INTO users_wardrobe (look, gender, slot_id, user_id) VALUES (?, ?, ?, ?)"
        };
        change.exec_drop(query, (&look.figure, look.gender.letter(), look.slot, user))?;
        Ok(change.commit()?)
    }
}
