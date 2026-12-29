//! Badges in the database.

use mysql::TxOpts;

use super::records::InsigniaRecords;
use super::{Insignia, Outcome, wear};
use crate::achievement::Worn;
use crate::store::{MySqlStore, StoreError};

/// All of somebody's, with how many people have each.
const OWN: &str = "SELECT b.id, b.badge_code, b.slot_id, \
         (SELECT COUNT(DISTINCT o.user_id) FROM users_badges o WHERE o.badge_code = b.badge_code) \
     FROM users_badges b WHERE b.user_id = ?";

type Found = (i32, String, i32, i32);

fn insignia((id, code, slot, owners): Found) -> Insignia {
    Insignia {
        id,
        code,
        slot,
        owners,
    }
}

impl InsigniaRecords for MySqlStore {
    fn insignia(&self, user: i32) -> Result<Vec<Insignia>, StoreError> {
        let own: Vec<Found> = self.conn()?.exec(format!("{OWN} ORDER BY b.id"), (user,))?;
        Ok(own.into_iter().map(insignia).collect())
    }

    fn insignia_worn(&self, user: i32) -> Result<Vec<Worn>, StoreError> {
        let query = format!("{OWN} AND b.slot_id > 0 ORDER BY b.slot_id, b.id");
        let worn: Vec<Found> = self.conn()?.exec(query, (user,))?;
        let worn = worn
            .into_iter()
            .map(|(_, code, slot, owners)| Worn { slot, code, owners });
        Ok(worn.collect())
    }

    fn wear_insignia(&self, user: i32, choice: &[(i32, String)]) -> Result<Outcome, StoreError> {
        let mut conn = self.conn()?;
        let mut change = conn.transaction(TxOpts::default())?;
        let own: Vec<Found> = change.exec(format!("{OWN} ORDER BY b.id FOR UPDATE"), (user,))?;
        let before: Vec<Insignia> = own.into_iter().map(insignia).collect();
        let mut after = before.clone();
        let outcome = wear(&mut after, choice);
        for (before, after) in before.iter().zip(&after) {
            if before.slot != after.slot {
                change.exec_drop(
                    "UPDATE users_badges SET slot_id = ? WHERE id = ?",
                    (after.slot, after.id),
                )?;
            }
        }
        change.commit()?;
        Ok(outcome)
    }

    fn insignia_of(&self, user: i32, code: &str) -> Result<(i32, i32), StoreError> {
        let mut conn = self.conn()?;
        let own: Option<i32> = conn.exec_first(
            "SELECT id FROM users_badges WHERE user_id = ? AND BINARY badge_code = ? \
             ORDER BY id LIMIT 1",
            (user, code),
        )?;
        let owners: Option<i32> = conn.exec_first(
            "SELECT COUNT(DISTINCT user_id) FROM users_badges WHERE badge_code = ?",
            (code,),
        )?;
        Ok((own.unwrap_or(0), owners.unwrap_or(0)))
    }

    fn most_decorated(&self) -> Result<Vec<i32>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT b.user_id FROM users_badges b INNER JOIN users u ON u.id = b.user_id \
             GROUP BY b.user_id ORDER BY COUNT(DISTINCT b.badge_code) DESC, b.user_id",
            (),
        )?)
    }

    fn strip_insignia(&self, user: i32, codes: &[String]) -> Result<(), StoreError> {
        let codes = codes.iter().map(|code| (user, code));
        Ok(self.conn()?.exec_batch(
            "DELETE FROM users_badges WHERE user_id = ? AND badge_code = ?",
            codes,
        )?)
    }
}
