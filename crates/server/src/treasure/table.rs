//! Treasure hunts, in the database.

use mysql::{Row, TxOpts};

use super::records::{Find, TreasureRecords};
use super::{Hunt, Hunts, Trail};
use crate::pet::Fauna;
use crate::prize::table::give;
use crate::purse::Currency;
use crate::shop::Receipt;
use crate::store::{Columns, MySqlStore, StoreError};

impl TreasureRecords for MySqlStore {
    fn hunts(&self) -> Result<Hunts, StoreError> {
        let mut conn = self.conn()?;
        let rows: Vec<Row> = conn.exec(
            "SELECT id, code, required_level, required_level_paying, reward_badge, \
             reward_item_id, reward_points, reward_points_type FROM treasure_hunts \
             WHERE enabled = 1",
            (),
        )?;
        let hunt = |row| {
            let mut row = Columns(row);
            Ok(Hunt {
                id: row.get("id")?,
                code: row.get("code")?,
                level: row.get("required_level")?,
                level_in_club: row.get("required_level_paying")?,
                badge: row.get("reward_badge")?,
                furniture: row.get("reward_item_id")?,
                pay: (
                    Currency::new(row.get("reward_points_type")?),
                    row.get("reward_points")?,
                ),
            })
        };
        Ok(Hunts {
            hunts: rows
                .into_iter()
                .map(hunt)
                .collect::<Result<_, StoreError>>()?,
            hidden: conn.exec(
                "SELECT hunt_id, item_id FROM treasure_hunt_items WHERE enabled = 1",
                (),
            )?,
            won: conn.exec(
                "SELECT DISTINCT hunt_id FROM treasure_hunt_progress WHERE completed = 1",
                (),
            )?,
        })
    }

    fn find_treasure(
        &self,
        find: &Find,
        fauna: &Fauna,
        now: i64,
    ) -> Result<(Trail, Option<Receipt>), StoreError> {
        let user = find.present.user;
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let noted = work.exec_iter(
            "INSERT IGNORE INTO treasure_hunt_finds (hunt_id, user_id, item_id, found_at) \
             VALUES (?, ?, ?, ?)",
            (find.hunt, user, find.item, now),
        )?;
        let is_new = noted.affected_rows() == 1;
        drop(noted);
        let found: Option<i32> = work.exec_first(
            "SELECT COUNT(*) FROM treasure_hunt_finds WHERE hunt_id = ? AND user_id = ?",
            (find.hunt, user),
        )?;
        let found = found.unwrap_or_default();
        let mut trail = Trail {
            found,
            is_over: found >= find.pieces,
        };
        if !is_new {
            return Ok((trail, None));
        }
        work.exec_drop(
            "INSERT INTO treasure_hunt_progress \
             (hunt_id, user_id, steps_completed, completed, completed_at) \
             VALUES (?, ?, ?, 0, 0) ON DUPLICATE KEY UPDATE steps_completed = VALUES(steps_completed)",
            (find.hunt, user, found),
        )?;
        if trail.is_over {
            let through = work.exec_iter(
                "UPDATE treasure_hunt_progress \
                 SET completed = 1, completed_at = IF(completed_at > 0, completed_at, ?) \
                 WHERE hunt_id = ? AND user_id = ? AND completed = 0",
                (now, find.hunt, user),
            )?;
            trail.is_over = through.affected_rows() == 1;
        }
        let mut receipt = None;
        if trail.is_over {
            receipt = give(&mut work, &find.present, fauna, now)?;
            if receipt.is_none() {
                tracing::warn!(
                    user,
                    hunt = find.hunt,
                    "there is nothing for a hunt after all"
                );
            }
        }
        work.commit()?;
        Ok((trail, receipt.or(trail.is_over.then(Receipt::default))))
    }
}
