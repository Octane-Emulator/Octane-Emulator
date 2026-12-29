//! The same in the database.

use mysql::{Row, TxOpts};

use super::records::RaidRecords;
use super::{Guard, Summary, Trigger, Wish};
use crate::shop::till::id_of;
use crate::store::{Columns, MySqlStore, StoreError};

impl RaidRecords for MySqlStore {
    fn guard_of(&self, room: i32) -> Result<(Guard, i32), StoreError> {
        let row: Option<Row> = self.conn()?.exec_first(
            "SELECT enabled, sensitivity, action_type, ban_duration, guard_enabled, guard_duration, \
             guard_sensitivity, last_raid_at FROM room_raid_protection WHERE room_id = ?",
            (room,),
        )?;
        let Some(mut row) = row.map(Columns) else {
            return Ok((Guard::default(), 0));
        };
        let wish = Wish {
            guard: Guard {
                is_on: row.get::<i32>("enabled")? != 0,
                sensitivity: row.get("sensitivity")?,
                bans: false,
                bans_for: row.get("ban_duration")?,
                keeps_out: row.get::<i32>("guard_enabled")? != 0,
                keeps_out_for: row.get("guard_duration")?,
                keeps_out_from: row.get("guard_sensitivity")?,
            },
            action: row.get("action_type")?,
        };
        let last_raid = row.get("last_raid_at")?;
        Ok((wish.granted().unwrap_or_default(), last_raid))
    }

    fn protect(&self, room: i32, guard: &Guard, now: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO room_raid_protection (room_id, enabled, sensitivity, action_type, ban_duration, \
             guard_enabled, guard_duration, guard_sensitivity, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) ON DUPLICATE KEY UPDATE \
             enabled = VALUES(enabled), sensitivity = VALUES(sensitivity), \
             action_type = VALUES(action_type), ban_duration = VALUES(ban_duration), \
             guard_enabled = VALUES(guard_enabled), guard_duration = VALUES(guard_duration), \
             guard_sensitivity = VALUES(guard_sensitivity), updated_at = VALUES(updated_at)",
            (
                room,
                guard.is_on,
                guard.sensitivity,
                guard.bans,
                guard.bans_for,
                guard.keeps_out,
                guard.keeps_out_for,
                guard.keeps_out_from,
                now,
            ),
        )?)
    }

    fn raid_begins(
        &self,
        room: i32,
        guard: &Guard,
        by: Trigger,
        now: i64,
    ) -> Result<i32, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        work.exec_drop(
            "INSERT INTO room_raid_protection (room_id, last_raid_at) VALUES (?, ?) \
             ON DUPLICATE KEY UPDATE last_raid_at = VALUES(last_raid_at)",
            (room, now),
        )?;
        let raid = id_of(&work.exec_iter(
            "INSERT INTO room_raid_incidents \
             (room_id, protection_enabled, sensitivity, action_type, trigger_type, started_at) \
             VALUES (?, ?, ?, ?, ?, ?)",
            (
                room,
                guard.is_on,
                guard.sensitivity,
                guard.bans,
                by.name(),
                now,
            ),
        )?);
        work.commit()?;
        Ok(raid)
    }

    fn raid_ends(&self, raid: i32, summary: &Summary) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE room_raid_incidents SET ended_at = ?, participants = ?, actioned_users = ?, \
             blocked_entries = ? WHERE id = ?",
            (
                summary.ended.div_euclid(1000),
                summary.participants,
                summary.shown_out,
                summary.kept_out,
                raid,
            ),
        )?)
    }
}
