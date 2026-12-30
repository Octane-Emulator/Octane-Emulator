//! What a website's orders ask, in the database.

use mysql::{TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use super::order::{Respects, Update};
use super::records::RconRecords;
use crate::friend::Asker;
use crate::store::{MySqlStore, StoreError};

/// Whether somebody has settings. A change that changes nothing is not counted by the database, so the count of what it
/// has changed does not tell.
fn has_settings(conn: &mut Prepared<PooledConn>, user: i32) -> Result<bool, StoreError> {
    let there: Option<i32> = conn.exec_first(
        "SELECT user_id FROM users_settings WHERE user_id = ? LIMIT 1",
        (user,),
    )?;
    Ok(there.is_some())
}

const fn letter(is_so: bool) -> &'static str {
    if is_so { "1" } else { "0" }
}

impl RconRecords for MySqlStore {
    fn set_motto(&self, user: i32, motto: &str) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET motto = ? WHERE id = ? LIMIT 1",
            (motto, user),
        )?)
    }

    fn mute_until(&self, user: i32, until: i64) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE users_settings SET mute_end_timestamp = LEAST(?, 2147483647) WHERE user_id = ? LIMIT 1",
            (until, user),
        )?;
        has_settings(&mut conn, user)
    }

    fn allow_naming(&self, user: i32, is_allowed: bool) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE users_settings SET allow_name_change = ? WHERE user_id = ? LIMIT 1",
            (letter(is_allowed), user),
        )?;
        has_settings(&mut conn, user)
    }

    fn ask_to_befriend(&self, asker: i32, user: i32) -> Result<Option<Asker>, StoreError> {
        let mut conn = self.conn()?;
        let result = conn.exec_iter(
            "INSERT IGNORE INTO messenger_friendrequests (user_to_id, user_from_id) VALUES (?, ?)",
            (user, asker),
        )?;
        let is_new = result.affected_rows() > 0;
        drop(result);
        if !is_new {
            return Ok(None);
        }
        let who: Option<(String, String)> =
            conn.exec_first("SELECT username, look FROM users WHERE id = ?", (asker,))?;
        Ok(who.map(|(name, figure)| Asker {
            id: asker,
            name,
            figure,
        }))
    }

    fn add_respects(&self, user: i32, by: Respects) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE users_settings SET \
                 respects_given = LEAST(CAST(respects_given AS SIGNED) + ?, 2147483647), \
                 respects_received = LEAST(CAST(respects_received AS SIGNED) + ?, 2147483647), \
                 daily_respect_points = LEAST(CAST(daily_respect_points AS SIGNED) + ?, 2147483647) \
             WHERE user_id = ? LIMIT 1",
            (by.given, by.received, by.left, user),
        )?;
        has_settings(&mut conn, user)
    }

    fn update_user(&self, user: i32, to: &Update) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        if !has_settings(&mut conn, user)? {
            return Ok(false);
        }
        let mut work = conn.transaction(TxOpts::default())?;
        // What is nothing leaves the column as it is.
        work.exec_drop(
            "UPDATE users_settings SET achievement_score = achievement_score + :score, \
                 block_following = COALESCE(:following, block_following), \
                 block_friendrequests = COALESCE(:requests, block_friendrequests), \
                 block_roominvites = COALESCE(:invites, block_roominvites), \
                 old_chat = COALESCE(:chat, old_chat), \
                 block_camera_follow = COALESCE(:camera, block_camera_follow) \
             WHERE user_id = :user LIMIT 1",
            params! {
                "score" => to.score,
                "following" => to.blocks_following.map(letter),
                "requests" => to.blocks_requests.map(letter),
                "invites" => to.blocks_invites.map(letter),
                "chat" => to.old_chat.map(letter),
                "camera" => to.still_camera.map(letter),
                "user" => user,
            },
        )?;
        if let Some(figure) = &to.figure {
            work.exec_drop(
                "UPDATE users SET look = ? WHERE id = ? LIMIT 1",
                (figure, user),
            )?;
        }
        work.commit()?;
        Ok(true)
    }
}
