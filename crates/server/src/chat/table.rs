//! The word filters, the bubbles, whom people ignore and what they have said.

use mysql::{PooledConn, Row};
use polaris_persistence::Prepared;

use super::{Bubble, ChatRecord, Entry, Word};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// How many words somebody may mask for themselves, and how long each may be.
const MOST_MASKED: usize = 100;
const LONGEST_MASKED: usize = 25;

/// How much of a line the log holds.
const LOGGED_LENGTH: usize = 255;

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
        masked_words: masked
            .iter()
            .filter_map(|word| masked_word(word))
            .take(MOST_MASKED)
            .collect(),
        owned_bubbles: owned.into_iter().collect(),
    })
}

/// A word somebody has masked, as it is looked for, if there is anything left of it.
fn masked_word(word: &str) -> Option<String> {
    let word: String = word
        .trim()
        .to_lowercase()
        .chars()
        .take(LONGEST_MASKED)
        .collect();
    (!word.is_empty()).then_some(word)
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

/// Writes down until when somebody is muted.
pub(crate) fn mute(conn: &mut Conn, user: i32, until: i64) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET mute_end_timestamp = ? WHERE user_id = ?",
        (until, user),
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
    use super::masked_word;

    #[test]
    fn a_masked_word_is_kept_as_it_is_looked_for() {
        assert_eq!(masked_word("  ÉTÉ ").as_deref(), Some("été"));
        assert_eq!(masked_word(&"x".repeat(40)), Some("x".repeat(25)));
        assert_eq!(masked_word("  "), None);
    }
}
