//! What friends have written to each other.
//!
//! A conversation keeps what is written in it in `messenger_messages`. Before there were conversations
//! there was only `chatlogs_private`, which is still written when the hotel keeps a log. One that has
//! nothing of its own yet is read from there, and takes the last of that along with the first thing
//! written in it.

use mysql::{Row, TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use super::letter::{Conversation, Draft, Letter, TEXT, Waiting};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// How much of the log a conversation takes along.
const MOST_TAKEN_ALONG: u32 = 500;
/// How much waits for somebody to be handed over at once.
const MOST_HANDED_OVER: u32 = 500;
/// How many days something written is kept.
const DAYS_KEPT: u32 = 30;
/// How much is kept of a conversation.
const MOST_KEPT: u32 = 500;
/// How much is thrown away at once.
const THROWN_AWAY_AT_ONCE: u64 = 1_000;

/// What two people have written to each other in the log, the last first.
const LOGGED: &str = "(SELECT id, user_from_id, message, timestamp FROM chatlogs_private \
         WHERE user_from_id = :one AND user_to_id = :other AND (:before = 0 OR id < :before) \
             AND (:blank OR message <> '') ORDER BY id DESC LIMIT :most) \
     UNION \
     (SELECT id, user_from_id, message, timestamp FROM chatlogs_private \
         WHERE user_from_id = :other AND user_to_id = :one AND (:before = 0 OR id < :before) \
             AND (:blank OR message <> '') ORDER BY id DESC LIMIT :most) \
     ORDER BY id DESC LIMIT :most";

/// Makes conversations of what somebody and others have in the log.
pub(crate) fn bring_along(conn: &mut Conn, user: i32) -> Result<(), StoreError> {
    conn.exec_drop(
        "INSERT INTO messenger_conversations (type, direct_key, created_at, updated_at) \
         SELECT 'direct', \
             CONCAT(LEAST(user_from_id, user_to_id), ':', GREATEST(user_from_id, user_to_id)), \
             MIN(FROM_UNIXTIME(timestamp)), MAX(FROM_UNIXTIME(timestamp)) \
         FROM chatlogs_private \
         WHERE (user_from_id = :user OR user_to_id = :user) \
             AND user_from_id > 0 AND user_to_id > 0 AND user_from_id <> user_to_id \
         GROUP BY LEAST(user_from_id, user_to_id), GREATEST(user_from_id, user_to_id) \
         ON DUPLICATE KEY UPDATE updated_at = GREATEST(updated_at, VALUES(updated_at))",
        params! { "user" => user },
    )?;
    Ok(conn.exec_drop(
        "INSERT IGNORE INTO messenger_members (conversation_id, user_id) \
         SELECT id, CAST(SUBSTRING_INDEX(direct_key, ':', 1) AS UNSIGNED) \
         FROM messenger_conversations WHERE type = 'direct' \
             AND (SUBSTRING_INDEX(direct_key, ':', 1) = :user \
                 OR SUBSTRING_INDEX(direct_key, ':', -1) = :user) \
         UNION ALL \
         SELECT id, CAST(SUBSTRING_INDEX(direct_key, ':', -1) AS UNSIGNED) \
         FROM messenger_conversations WHERE type = 'direct' \
             AND (SUBSTRING_INDEX(direct_key, ':', 1) = :user \
                 OR SUBSTRING_INDEX(direct_key, ':', -1) = :user)",
        params! { "user" => user },
    )?)
}

/// The conversations somebody is in, the one in which something happened last first.
pub(crate) fn conversations(conn: &mut Conn, user: i32) -> Result<Vec<Conversation>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        "SELECT c.id, c.type = 'group' AS is_group, \
             CASE WHEN c.type = 'direct' \
                 THEN COALESCE(MAX(CASE WHEN peer.user_id <> :user THEN peer.user_id END), 0) \
                 ELSE 0 END AS participant_id, \
             COALESCE(c.name, MAX(CASE WHEN peer.user_id <> :user THEN users.username END), '') \
                 AS display_name, \
             COALESCE(MAX(m.id), 0) AS last_message_id, \
             COUNT(DISTINCT CASE WHEN m.id > COALESCE(member.last_read_message_id, 0) \
                 AND m.sender_id <> :user THEN m.id END) AS unread_count, \
             UNIX_TIMESTAMP(c.updated_at) AS at \
         FROM messenger_members member \
         JOIN messenger_conversations c ON c.id = member.conversation_id \
         JOIN messenger_members peer ON peer.conversation_id = c.id AND peer.left_at IS NULL \
         LEFT JOIN users ON users.id = peer.user_id \
         LEFT JOIN messenger_messages m ON m.conversation_id = c.id \
         WHERE member.user_id = :user AND member.left_at IS NULL \
         GROUP BY c.id, c.type, c.name, member.last_read_message_id, c.updated_at \
         ORDER BY c.updated_at DESC",
        params! { "user" => user },
    )?;
    let conversation = |row| {
        let mut row = Columns(row);
        Ok(Conversation {
            id: row.get("id")?,
            is_group: row.flag("is_group")?,
            with: row.get("participant_id")?,
            name: row.get("display_name")?,
            last: row.get("last_message_id")?,
            unread: row.get("unread_count")?,
            at: row.get("at")?,
        })
    };
    rows.into_iter().map(conversation).collect()
}

/// Who is in a conversation.
pub(crate) fn members(conn: &mut Conn, conversation: i32) -> Result<Vec<i32>, StoreError> {
    Ok(conn.exec(
        "SELECT user_id FROM messenger_members WHERE conversation_id = ? AND left_at IS NULL",
        (conversation,),
    )?)
}

/// What was written in a conversation before this, or the last of it when that is 0, as far as somebody
/// was in it. The last comes first.
pub(crate) fn letters(
    conn: &mut Conn,
    conversation: i32,
    user: i32,
    before: i32,
    most: i32,
) -> Result<Vec<Letter>, StoreError> {
    // The whole conversation decides, and not this page: whoever has come to its first letter is not
    // to go on in the log.
    let has_letters: Option<i32> = conn.exec_first(
        "SELECT 1 FROM messenger_messages WHERE conversation_id = ? LIMIT 1",
        (conversation,),
    )?;
    if has_letters.is_none()
        && let Some((one, other)) = the_two(conn, conversation)?
        && (one == user || other == user)
    {
        return logged(conn, conversation, (one, other), before, most);
    }
    let rows: Vec<Row> = conn.exec(
        "SELECT m.id, m.sender_id, m.type, m.message, m.metadata, \
             UNIX_TIMESTAMP(m.created_at) AS at \
         FROM messenger_messages m \
         JOIN messenger_members member \
             ON member.conversation_id = m.conversation_id AND member.user_id = :user \
         WHERE m.conversation_id = :conversation AND (:before = 0 OR m.id < :before) \
             AND (member.joined_message_id IS NULL OR m.id >= member.joined_message_id) \
             AND (member.left_message_id IS NULL OR m.id <= member.left_message_id) \
         ORDER BY m.id DESC LIMIT :most",
        params! {
            "user" => user, "conversation" => conversation, "before" => before, "most" => most,
        },
    )?;
    let letter = |row| {
        let mut row = Columns(row);
        Ok(Letter {
            id: row.get("id")?,
            conversation,
            from: row.get("sender_id")?,
            kind: row.get("type")?,
            text: row.get("message")?,
            extra: row.get_or("metadata", String::new())?,
            at: row.get("at")?,
        })
    };
    rows.into_iter().map(letter).collect()
}

/// The two people a conversation is between, if it is of two.
fn the_two(conn: &mut Conn, conversation: i32) -> Result<Option<(i32, i32)>, StoreError> {
    let key: Option<String> = conn
        .exec_first(
            "SELECT direct_key FROM messenger_conversations WHERE id = ? AND type = 'direct'",
            (conversation,),
        )?
        .flatten();
    Ok(key.and_then(|key| {
        let (one, other) = key.split_once(':')?;
        Some((one.parse().ok()?, other.parse().ok()?))
    }))
}

fn logged(
    conn: &mut Conn,
    conversation: i32,
    (one, other): (i32, i32),
    before: i32,
    most: i32,
) -> Result<Vec<Letter>, StoreError> {
    let lines: Vec<(i32, i32, String, i64)> = conn.exec(
        LOGGED,
        params! {
            "one" => one, "other" => other, "before" => before, "most" => most, "blank" => true,
        },
    )?;
    let letter = |(id, from, text, at)| Letter {
        id,
        conversation,
        from,
        kind: TEXT,
        text,
        extra: String::new(),
        at,
    };
    Ok(lines.into_iter().map(letter).collect())
}

/// Writes down something for somebody, in the conversation of these two.
pub(crate) fn write_to(
    conn: &mut Conn,
    user: i32,
    draft: &Draft,
    now: i64,
) -> Result<Letter, StoreError> {
    let (one, other) = (draft.from.min(user), draft.from.max(user));
    let mut work = conn.transaction(TxOpts::default())?;
    let conversation = work
        .exec_iter(
            "INSERT INTO messenger_conversations (type, direct_key) VALUES ('direct', ?) \
             ON DUPLICATE KEY UPDATE id = LAST_INSERT_ID(id), updated_at = CURRENT_TIMESTAMP",
            (format!("{one}:{other}"),),
        )?
        .last_insert_id();
    let conversation = number(conversation)?;
    for member in [draft.from, user] {
        work.exec_drop(
            "INSERT INTO messenger_members (conversation_id, user_id) VALUES (?, ?) \
             ON DUPLICATE KEY UPDATE left_at = NULL, left_message_id = NULL",
            (conversation, member),
        )?;
    }
    let has_letters: Option<i32> = work.exec_first(
        "SELECT 1 FROM messenger_messages WHERE conversation_id = ? LIMIT 1",
        (conversation,),
    )?;
    if has_letters.is_none() {
        work.exec_drop(
            format!(
                "INSERT INTO messenger_messages \
                     (conversation_id, sender_id, type, message, metadata, created_at) \
                 SELECT :conversation, logged.user_from_id, 0, LEFT(logged.message, 255), NULL, \
                     FROM_UNIXTIME(logged.timestamp) \
                 FROM ({LOGGED}) logged ORDER BY logged.id"
            ),
            params! {
                "conversation" => conversation, "one" => one, "other" => other, "before" => 0,
                "most" => MOST_TAKEN_ALONG, "blank" => false,
            },
        )?;
    }
    let letter = write(&mut work, conversation, draft, now)?;
    work.commit()?;
    Ok(letter)
}

/// Writes down something in a conversation there is.
pub(crate) fn write_in(
    conn: &mut Conn,
    conversation: i32,
    draft: &Draft,
    now: i64,
) -> Result<Letter, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let letter = write(&mut work, conversation, draft, now)?;
    work.commit()?;
    Ok(letter)
}

fn write(
    work: &mut Prepared<mysql::Transaction<'_>>,
    conversation: i32,
    draft: &Draft,
    now: i64,
) -> Result<Letter, StoreError> {
    let id = work
        .exec_iter(
            "INSERT INTO messenger_messages (conversation_id, sender_id, type, message, metadata) \
             VALUES (?, ?, ?, ?, ?)",
            (
                conversation,
                draft.from,
                draft.kind,
                &draft.text,
                &draft.extra,
            ),
        )?
        .last_insert_id();
    work.exec_drop(
        "UPDATE messenger_conversations SET updated_at = CURRENT_TIMESTAMP WHERE id = ?",
        (conversation,),
    )?;
    Ok(Letter {
        id: number(id)?,
        conversation,
        from: draft.from,
        kind: draft.kind,
        text: draft.text.clone(),
        extra: draft.extra.clone().unwrap_or_default(),
        at: now,
    })
}

/// The number the database has given to something new, as far as the client can count.
fn number(id: Option<u64>) -> Result<i32, StoreError> {
    id.and_then(|id| i32::try_from(id).ok())
        .ok_or_else(|| StoreError::Column {
            column: "id",
            problem: "it is no number the client could read".to_owned(),
        })
}

/// Writes down how far somebody has read. Says whether that is something they can have read.
pub(crate) fn mark_read(
    conn: &mut Conn,
    conversation: i32,
    user: i32,
    letter: i32,
) -> Result<bool, StoreError> {
    // Whoever reads the same again changes nothing, and has read it all the same.
    let can_read: Option<i32> = conn.exec_first(
        "SELECT 1 FROM messenger_members member \
         JOIN messenger_messages message ON message.conversation_id = member.conversation_id \
         WHERE member.conversation_id = ? AND member.user_id = ? AND member.left_at IS NULL \
             AND message.id = ? \
             AND (member.joined_message_id IS NULL OR message.id >= member.joined_message_id) \
             AND (member.left_message_id IS NULL OR message.id <= member.left_message_id)",
        (conversation, user, letter),
    )?;
    if can_read.is_none() {
        return Ok(false);
    }
    conn.exec_drop(
        "UPDATE messenger_members \
         SET last_read_message_id = GREATEST(COALESCE(last_read_message_id, 0), ?) \
         WHERE conversation_id = ? AND user_id = ?",
        (letter, conversation, user),
    )?;
    Ok(true)
}

/// Throws away some of what is older than the hotel keeps it, or more than it keeps of a conversation. Says whether there
/// may be more of it.
pub(crate) fn throw_away_old(conn: &mut Conn) -> Result<bool, StoreError> {
    let expired = conn.exec_iter(
        "DELETE FROM messenger_messages WHERE created_at < UTC_TIMESTAMP() - INTERVAL ? DAY LIMIT ?",
        (DAYS_KEPT, THROWN_AWAY_AT_ONCE),
    )?;
    let mut left = THROWN_AWAY_AT_ONCE.saturating_sub(expired.affected_rows());
    drop(expired);
    if left == 0 {
        return Ok(true);
    }
    // Holding every letter against all that came after it takes seconds, and this a moment.
    let full: Vec<u64> = conn.exec(
        "SELECT conversation_id FROM messenger_messages \
         GROUP BY conversation_id HAVING COUNT(*) > ?",
        (MOST_KEPT,),
    )?;
    for conversation in full {
        let last: Option<u64> = conn.exec_first(
            "SELECT id FROM messenger_messages WHERE conversation_id = ? \
             ORDER BY id DESC LIMIT 1 OFFSET ?",
            (conversation, MOST_KEPT),
        )?;
        let Some(last) = last else { continue };
        let thrown_away = conn.exec_iter(
            "DELETE FROM messenger_messages WHERE conversation_id = ? AND id <= ? \
             ORDER BY id LIMIT ?",
            (conversation, last, left),
        )?;
        left = left.saturating_sub(thrown_away.affected_rows());
        if left == 0 {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Writes down in the log what somebody has written to somebody.
pub(crate) fn log(
    conn: &mut Conn,
    from: i32,
    to: i32,
    text: &str,
    now: i64,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO chatlogs_private (user_from_id, user_to_id, message, timestamp) \
         VALUES (?, ?, ?, ?)",
        (from, to, text, now),
    )?)
}

/// Keeps something for somebody who is not in the hotel.
pub(crate) fn keep_for(
    conn: &mut Conn,
    user: i32,
    from: i32,
    text: &str,
    now: i64,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO messenger_offline (user_id, user_from_id, message, sended_on) \
         VALUES (?, ?, ?, ?)",
        (user, from, text, now),
    )?)
}

/// What was kept for somebody, the oldest first. It is kept no longer.
pub(crate) fn hand_over(conn: &mut Conn, user: i32) -> Result<Vec<Waiting>, StoreError> {
    let waiting: Vec<(i32, i32, String, i64)> = conn.exec(
        "SELECT id, user_from_id, message, sended_on FROM messenger_offline \
         WHERE user_id = ? ORDER BY id LIMIT ?",
        (user, MOST_HANDED_OVER),
    )?;
    if let Some((last, ..)) = waiting.last() {
        conn.exec_drop(
            "DELETE FROM messenger_offline WHERE user_id = ? AND id <= ?",
            (user, last),
        )?;
    }
    let waiting = waiting.into_iter();
    Ok(waiting
        .map(|(id, from, text, at)| Waiting { id, from, text, at })
        .collect())
}
