//! Who has named whom, in the database.

use mysql::{Row, params};

use super::Mention;
use super::records::{MentionRecords, Told};
use crate::store::{Columns, MySqlStore, StoreError};

impl MentionRecords for MySqlStore {
    fn name_people(&self, told: &Told) -> Result<Vec<(i32, i32)>, StoreError> {
        let mut conn = self.conn()?;
        let by = told.mention.by;
        let mut users = told.present.clone();
        if !told.absent.is_empty() && users.len() < told.most {
            let marks = vec!["?"; told.absent.len()].join(", ");
            let blocks = if told.minds_blocks {
                "AND NOT EXISTS (SELECT 1 FROM users_blocked b WHERE b.user_id = u.id AND b.target_id = ?)"
            } else {
                "AND ? > 0"
            };
            let mut values: Vec<mysql::Value> = told.absent.iter().map(Into::into).collect();
            values.extend([by, by, by].map(mysql::Value::from));
            let found: Vec<i32> = conn.exec(
                format!(
                    "SELECT u.id FROM users u LEFT JOIN users_settings s ON s.user_id = u.id \
                     WHERE u.username IN ({marks}) AND u.id <> ? AND COALESCE(s.mentions_enabled, '1') = '1' \
                     AND NOT EXISTS (SELECT 1 FROM users_ignored i WHERE i.user_id = u.id AND i.target_id = ?) \
                     {blocks}"
                ),
                values,
            )?;
            for user in found {
                if users.len() < told.most && !users.contains(&user) {
                    users.push(user);
                }
            }
        }

        let mention = &told.mention;
        let mut written = Vec::new();
        for user in users {
            let row = conn.exec_iter(
                "INSERT INTO habbo_mentions (target_user_id, sender_user_id, sender_username, room_id, room_name, \
                     message, mention_type, timestamp, `read`) \
                 VALUES (:user, :by, :name, :room, :room_name, :text, :kind, :at, 0)",
                params! {
                    user,
                    by,
                    "name" => &mention.name,
                    "room" => mention.room,
                    "room_name" => &mention.room_name,
                    "text" => &mention.text,
                    "kind" => mention.kind,
                    "at" => mention.at,
                },
            )?;
            if let Some(id) = row.last_insert_id().and_then(|id| i32::try_from(id).ok()) {
                written.push((user, id));
            }
        }
        Ok(written)
    }

    fn mentions(&self, user: i32, before: i32, count: i32) -> Result<Vec<Mention>, StoreError> {
        let rows: Vec<Row> = self.conn()?.exec(
            "SELECT m.id, m.sender_user_id, m.sender_username, COALESCE(u.look, '') AS look, m.room_id, m.room_name, \
                 m.message, m.mention_type, m.timestamp, m.`read` = 1 AS is_read \
             FROM habbo_mentions m LEFT JOIN users u ON u.id = m.sender_user_id \
             WHERE m.target_user_id = :user AND (:before <= 0 OR m.id < :before) ORDER BY m.id DESC LIMIT :count",
            params! { user, before, "count" => count.saturating_add(1) },
        )?;
        rows.into_iter()
            .map(|row| {
                let mut row = Columns(row);
                Ok(Mention {
                    id: row.get("id")?,
                    by: row.get("sender_user_id")?,
                    name: row.get("sender_username")?,
                    figure: row.get("look")?,
                    room: row.get("room_id")?,
                    room_name: row.get("room_name")?,
                    text: row.get("message")?,
                    kind: row.get("mention_type")?,
                    at: row.get("timestamp")?,
                    is_read: row.get("is_read")?,
                })
            })
            .collect()
    }

    fn clear_mentions(&self, user: i32, before: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "DELETE FROM habbo_mentions WHERE target_user_id = ? AND `read` = 1 AND timestamp < ?",
            (user, before),
        )?)
    }

    fn read_mentions(&self, user: i32, which: Option<i32>) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE habbo_mentions SET `read` = 1 WHERE target_user_id = :user AND `read` = 0 \
             AND (:which IS NULL OR id = :which)",
            params! { user, which },
        )?)
    }

    fn drop_mention(&self, user: i32, which: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "DELETE FROM habbo_mentions WHERE target_user_id = ? AND id = ?",
            (user, which),
        )?)
    }

    fn hear_mentions(&self, user: i32, names: bool, crowds: bool) -> Result<(), StoreError> {
        let flag = |is_on| if is_on { "1" } else { "0" };
        Ok(self.conn()?.exec_drop(
            "UPDATE users_settings SET mentions_enabled = ?, mass_mentions_enabled = ? WHERE user_id = ?",
            (flag(names), flag(crowds), user),
        )?)
    }
}
