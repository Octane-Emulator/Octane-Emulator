//! The word filters, the bubbles, whom people ignore and what they have said.

use mysql::Row;
use octane_persistence::{PooledConn, Prepared};

use super::records::WordRecords;
use super::words::{add_own, own_word};
use super::{Bubble, ChatRecord, Entry, Word};
use crate::store::{Columns, MySqlStore, StoreError};

type Conn = Prepared<PooledConn>;

/// How much of a line the log holds.
const LOGGED_LENGTH: usize = 255;

impl WordRecords for MySqlStore {
    fn ban_word(&self, room: i32, word: &str, is_banned: bool) -> Result<(), StoreError> {
        let query = if is_banned {
            "INSERT IGNORE INTO room_wordfilter (room_id, word) VALUES (?, ?)"
        } else {
            "DELETE FROM room_wordfilter WHERE room_id = ? AND word = ?"
        };
        Ok(self.conn()?.exec_drop(query, (room, word))?)
    }

    fn mask_word(&self, user: i32, word: &str, is_masked: bool) -> Result<(), StoreError> {
        let query = if is_masked {
            "INSERT IGNORE INTO users_wordfilter (user_id, word) VALUES (?, ?)"
        } else {
            "DELETE FROM users_wordfilter WHERE user_id = ? AND word = ?"
        };
        Ok(self.conn()?.exec_drop(query, (user, word))?)
    }

    fn pick_room(&self, room: i32, is_picked: bool) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE rooms SET is_staff_picked = ? WHERE id = ?",
            (if is_picked { "1" } else { "0" }, room),
        )?)
    }
}

/// The words of the hotel's filter. Those that only count in a name's prefix are left out.
pub(crate) fn words(conn: &mut Conn) -> Result<Vec<Word>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        "SELECT `key`, replacement, hide, report, mute FROM wordfilter WHERE prefix_only = '0'",
        (),
    )?;
    rows.into_iter()
        .map(|row| {
            let mut row = Columns(row);
            Ok(Word {
                text: row.get("key")?,
                replacement: row.get("replacement")?,
                hides: row.flag("hide")?,
                is_reported: row.flag("report")?,
                mute_for: row.get("mute")?,
            })
        })
        .collect()
}

/// The bubbles the hotel has listed.
pub(crate) fn bubbles(conn: &mut Conn) -> Result<Vec<Bubble>, StoreError> {
    let rows: Vec<(i32, String, i32, bool, bool)> = conn.exec(
        "SELECT type, permission, catalog_item_id, triggers_talking_furniture, overridable \
         FROM chat_bubbles",
        (),
    )?;
    Ok(rows
        .into_iter()
        .map(|(number, permission, sold_by, stirs, gives_way)| Bubble {
            number,
            permission,
            sold_by,
            stirs_furniture: stirs,
            gives_way,
        })
        .collect())
}

/// The words a room does not allow.
pub(crate) fn banned_words(conn: &mut Conn, room: i32) -> Result<Vec<String>, StoreError> {
    Ok(conn.exec(
        "SELECT word FROM room_wordfilter WHERE room_id = ?",
        (room,),
    )?)
}

/// What is kept of somebody's chat, given until when they are muted.
pub(crate) fn record(
    conn: &mut Conn,
    user: i32,
    muted_until: i64,
) -> Result<ChatRecord, StoreError> {
    let masked: Vec<String> = conn.exec(
        "SELECT word FROM users_wordfilter WHERE user_id = ?",
        (user,),
    )?;
    let mut masked_words = Vec::new();
    for word in masked.iter().filter_map(|word| own_word(word)) {
        add_own(&mut masked_words, &word);
    }
    let blocked: Vec<i32> = conn.exec(
        "SELECT target_id FROM users_blocked WHERE user_id = ?",
        (user,),
    )?;
    let owned: Vec<i32> = conn.exec(
        "SELECT style_id FROM users_chat_styles WHERE user_id = ?",
        (user,),
    )?;
    Ok(ChatRecord {
        muted_until,
        ignored: conn.exec(
            "SELECT target_id FROM users_ignored WHERE user_id = ?",
            (user,),
        )?,
        blocked: blocked.into_iter().collect(),
        masked_words,
        owned_bubbles: owned.into_iter().collect(),
    })
}

/// Writes down that somebody ignores somebody else, and perhaps another no longer.
pub(crate) fn ignore(
    conn: &mut Conn,
    user: i32,
    other: i32,
    no_longer: Option<i32>,
) -> Result<(), StoreError> {
    if let Some(no_longer) = no_longer {
        stop_ignoring(conn, user, no_longer)?;
    }
    Ok(conn.exec_drop(
        "INSERT INTO users_ignored (user_id, target_id) VALUES (?, ?)",
        (user, other),
    )?)
}

/// Writes down that somebody ignores somebody else no longer.
pub(crate) fn stop_ignoring(conn: &mut Conn, user: i32, other: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM users_ignored WHERE user_id = ? AND target_id = ?",
        (user, other),
    )?)
}

/// Writes down until when somebody is muted, or with 0 that they are not any more.
pub(crate) fn mute(conn: &mut Conn, user: i32, until: i64) -> Result<(), StoreError> {
    conn.exec_drop(
        "UPDATE users_settings SET mute_end_timestamp = LEAST(?, 2147483647) WHERE user_id = ?",
        (until, user),
    )?;
    if until > 0 {
        return Ok(());
    }
    // They would be muted by what was done to them again, as soon as they come in.
    Ok(conn.exec_drop(
        "UPDATE sanctions SET mute_duration = 0 WHERE habbo_id = ? AND mute_duration > 0",
        (user,),
    )?)
}

/// Writes down which bubble somebody talks in, and how large they read.
pub(crate) fn choose_bubble(
    conn: &mut Conn,
    user: i32,
    bubble: i32,
    text_size: Option<i32>,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET chat_color = ?, chat_font_size = COALESCE(?, chat_font_size) \
         WHERE user_id = ?",
        (bubble, text_size, user),
    )?)
}

/// Writes down what somebody has said.
pub(crate) fn log(conn: &mut Conn, entry: &Entry) -> Result<(), StoreError> {
    let text: String = entry.text.chars().take(LOGGED_LENGTH).collect();
    Ok(conn.exec_drop(
        "INSERT INTO chatlogs_room (user_from_id, user_to_id, message, timestamp, room_id) \
         VALUES (?, ?, ?, ?, ?)",
        (
            entry.from,
            entry.to.unwrap_or(0),
            text,
            entry.at,
            entry.room,
        ),
    )?)
}

#[cfg(test)]
mod tests {
    use super::own_word;

    #[test]
    fn a_masked_word_is_kept_as_it_is_looked_for() {
        assert_eq!(own_word("  ÉTÉ ").as_deref(), Some("été"));
        assert_eq!(own_word(&"x".repeat(40)), Some("x".repeat(25)));
        assert_eq!(own_word("  "), None);
    }
}
