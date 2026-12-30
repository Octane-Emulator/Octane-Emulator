//! Who may do what, in the database.

use mysql::{Row, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::records::{OwnChange, PermissionRecords, RankChanges};
use super::{Deed, Loan, Own};
use crate::account::Grant;
use crate::store::{Columns, MySqlStore, StoreError};

/// How long a text may be in the list of what was done.
const LONGEST_TEXT: usize = 64;

fn short(text: &str) -> String {
    text.chars().take(LONGEST_TEXT).collect()
}

/// What these people have of their own.
pub(crate) fn own(
    conn: &mut Prepared<PooledConn>,
    users: &[i32],
    now: i64,
) -> Result<Vec<(i32, Own)>, StoreError> {
    if users.is_empty() {
        return Ok(Vec::new());
    }
    let users: Vec<String> = users.iter().map(ToString::to_string).collect();
    // Numbers, so there is nothing in it but digits.
    let question = format!(
        "SELECT user_id, permission_key, value, expires_at, reason, created_by_name \
         FROM user_permission_overrides \
         WHERE user_id IN ({}) AND (expires_at <= 0 OR expires_at > ?) \
         ORDER BY BINARY permission_key",
        users.join(",")
    );
    let rows: Vec<Row> = conn.exec(question, (now,))?;
    let own = rows.into_iter().map(|row| {
        let mut row = Columns(row);
        let own = Own {
            key: row.get("permission_key")?,
            grant: match row.get::<i32>("value")? {
                1 => Grant::Held,
                2 => Grant::InOwnRooms,
                _ => Grant::Denied,
            },
            until: row.get("expires_at")?,
            reason: row.get("reason")?,
            by: row.get("created_by_name")?,
        };
        Ok((row.get("user_id")?, own))
    });
    own.collect()
}

impl PermissionRecords for MySqlStore {
    fn own_permissions(&self, users: &[i32], now: i64) -> Result<Vec<(i32, Own)>, StoreError> {
        own(&mut self.conn()?, users, now)
    }

    fn change_own_permission(&self, change: &OwnChange) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let OwnChange { user, key, at, .. } = change;
        let before: Option<i32> = work.exec_first(
            "SELECT value FROM user_permission_overrides \
             WHERE user_id = ? AND permission_key = ? AND (expires_at <= 0 OR expires_at > ?) \
             FOR UPDATE",
            (user, key, at),
        )?;
        let (action, after) = if let Some(own) = &change.own {
            work.exec_drop(
                "INSERT INTO user_permission_overrides (user_id, permission_key, value, \
                     expires_at, reason, created_by, created_by_name, created_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?) \
                 ON DUPLICATE KEY UPDATE value = VALUES(value), \
                     expires_at = VALUES(expires_at), reason = VALUES(reason), \
                     created_by = VALUES(created_by), \
                     created_by_name = VALUES(created_by_name), created_at = VALUES(created_at)",
                (
                    user,
                    key,
                    own.value(),
                    own.until.max(0),
                    &own.reason,
                    change.by.0,
                    &change.by.1,
                    at,
                ),
            )?;
            ("override_set", own.value().to_string())
        } else {
            let gone = work.exec_iter(
                "DELETE FROM user_permission_overrides \
                 WHERE user_id = ? AND permission_key = ? LIMIT 1",
                (user, key),
            )?;
            if gone.affected_rows() == 0 {
                return Ok(false);
            }
            ("override_removed", "-".to_owned())
        };
        work.exec_drop(
            "INSERT INTO permission_audit (timestamp, actor_id, actor_name, action, target_type, \
                 target_id, subject, old_value, new_value, via) \
             VALUES (?, ?, ?, ?, 'user', ?, ?, ?, ?, ?)",
            (
                at,
                change.by.0,
                short(&change.by.1),
                action,
                user,
                short(key),
                before.map_or_else(|| "-".to_owned(), |before| before.to_string()),
                after,
                short(&change.via),
            ),
        )?;
        work.commit()?;
        Ok(true)
    }

    fn note_rank_changes(&self, all: &RankChanges) -> Result<(), StoreError> {
        let rows = all.changes.iter().map(|change| {
            (
                all.at,
                all.by.0,
                short(&all.by.1),
                change.rank,
                short(&change.key),
                short(&change.before),
                short(&change.after),
                all.via,
            )
        });
        self.conn()?.exec_batch(
            "INSERT INTO permission_audit (timestamp, actor_id, actor_name, action, target_type, \
                 target_id, subject, old_value, new_value, via) \
             VALUES (?, ?, ?, 'permission_changed', 'rank', ?, ?, ?, ?, ?)",
            rows,
        )?;
        Ok(())
    }

    fn permission_deeds(&self, user: Option<i32>, most: i32) -> Result<Vec<Deed>, StoreError> {
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT timestamp, actor_name, target_type, target_id, subject, old_value, new_value, \
                 via \
             FROM permission_audit WHERE ? IS NULL OR (target_type = 'user' AND target_id = ?) \
             ORDER BY id DESC LIMIT ?",
            (user, user, most),
        )?;
        let deeds = rows.into_iter().map(|row| {
            let mut row = Columns(row);
            Ok(Deed {
                at: row.get("timestamp")?,
                by: row.get("actor_name")?,
                to_rank: row.get::<String>("target_type")? == "rank",
                target: row.get("target_id")?,
                subject: row.get("subject")?,
                before: row.get("old_value")?,
                after: row.get("new_value")?,
                via: row.get("via")?,
            })
        });
        deeds.collect()
    }

    fn rank_on_loan(&self, user: i32) -> Result<Option<Loan>, StoreError> {
        let row: Option<Row> = self.conn()?.exec_first(
            "SELECT rank_id, previous_rank_id, expires_at, reason \
             FROM user_temporary_ranks WHERE user_id = ? LIMIT 1",
            (user,),
        )?;
        let loan = row.map(|row| {
            let mut row = Columns(row);
            Ok(Loan {
                rank: row.get("rank_id")?,
                then: row.get("previous_rank_id")?,
                until: row.get("expires_at")?,
                reason: row.get("reason")?,
            })
        });
        loan.transpose()
    }
}
