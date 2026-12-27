//! Forums in the database.

use mysql::{TxOpts, params};

use super::records::ForumRecords;
use super::{Condition, Last, MOST_LISTED, PER_PAGE, Post, Reader, Thread, Totals};
use crate::shop::till::id_of;
use crate::store::{Columns, MySqlStore, StoreError};

/// What is read of a thread. It takes `seen`, until when whoever looks has read the forum.
const THREAD: &str = "SELECT t.id, t.guild_id, t.opener_id, o.username AS opener, t.subject, \
         t.created_at, t.updated_at, t.state, t.pinned, t.locked, t.admin_id, \
         a.username AS admin, \
         (SELECT COUNT(*) FROM guilds_forums_comments WHERE thread_id = t.id) AS posts, \
         (SELECT COUNT(*) FROM guilds_forums_comments \
             WHERE thread_id = t.id AND created_at > :seen) AS unread, \
         l.id AS last_id, l.user_id AS last_user, w.username AS last_name, \
         l.created_at AS last_at \
     FROM guilds_forums_threads t \
     LEFT JOIN users o ON o.id = t.opener_id \
     LEFT JOIN users a ON a.id = t.admin_id \
     LEFT JOIN guilds_forums_comments l ON l.id = \
         (SELECT MAX(id) FROM guilds_forums_comments WHERE thread_id = t.id) \
     LEFT JOIN users w ON w.id = l.user_id";

/// What is read of something that is written in one.
const POST: &str = "SELECT c.id, c.user_id, u.username, u.look, s.forums_post_count, \
         c.created_at, c.message, c.state, c.admin_id, a.username AS admin \
     FROM guilds_forums_comments c \
     LEFT JOIN users u ON u.id = c.user_id \
     LEFT JOIN users_settings s ON s.user_id = c.user_id \
     LEFT JOIN users a ON a.id = c.admin_id";

/// Writes down that somebody has written something.
const WRITE: &str = "INSERT INTO guilds_forums_comments (thread_id, user_id, message, created_at) \
     VALUES (?, ?, ?, ?)";
const COUNT_WRITTEN: &str =
    "UPDATE users_settings SET forums_post_count = forums_post_count + 1 WHERE user_id = ?";

fn thread(mut row: Columns) -> Result<Thread, StoreError> {
    let last = match row.get::<Option<i32>>("last_id")? {
        Some(id) => Some(Last {
            id,
            user: row.get("last_user")?,
            name: row.get_or("last_name", String::new())?,
            at: row.get("last_at")?,
        }),
        None => None,
    };
    Ok(Thread {
        id: row.get("id")?,
        guild: row.get_or("guild_id", 0)?,
        opener: (
            row.get_or("opener_id", 0)?,
            row.get_or("opener", String::new())?,
        ),
        subject: row.get_or("subject", String::new())?,
        started: row.get_or("created_at", 0)?,
        updated: row.get_or("updated_at", 0)?,
        condition: Condition::numbered(row.get_or("state", 0)?),
        is_pinned: row.get_or("pinned", 0)? > 0,
        is_locked: row.get_or("locked", 0)? > 0,
        admin: (
            row.get_or("admin_id", 0)?,
            row.get_or("admin", String::new())?,
        ),
        posts: row.get("posts")?,
        unread: row.get("unread")?,
        last,
    })
}

fn post(mut row: Columns, place: i32) -> Result<Post, StoreError> {
    Ok(Post {
        id: row.get("id")?,
        place,
        user: row.get("user_id")?,
        name: row.get_or("username", String::new())?,
        figure: row.get_or("look", String::new())?,
        written: row.get_or("forums_post_count", 0)?,
        at: row.get("created_at")?,
        text: row.get("message")?,
        condition: Condition::numbered(row.get("state")?),
        admin: (row.get("admin_id")?, row.get_or("admin", String::new())?),
    })
}

impl ForumRecords for MySqlStore {
    fn threads(
        &self,
        guild: i32,
        reader: Reader,
        from: i32,
        seen: i64,
    ) -> Result<Vec<Thread>, StoreError> {
        let hidden = [Condition::Hidden, Condition::HiddenByStaff]
            .map(|condition| (!reader.sees(condition)).then(|| condition.number()));
        let rows = self.conn()?.exec(
            format!(
                "{THREAD} WHERE t.guild_id = :guild \
                     AND NOT (t.state <=> :hidden OR t.state <=> :by_staff) \
                 ORDER BY t.pinned > 0 DESC, t.updated_at DESC, t.id DESC LIMIT :from, :most"
            ),
            params! {
                "seen" => seen,
                "guild" => guild,
                // A state that nothing is in hides nothing.
                "hidden" => hidden[0].map_or(-1, i32::from),
                "by_staff" => hidden[1].map_or(-1, i32::from),
                "from" => from.max(0),
                "most" => PER_PAGE,
            },
        )?;
        rows.into_iter().map(|row| thread(Columns(row))).collect()
    }

    fn thread(&self, id: i32) -> Result<Option<Thread>, StoreError> {
        let row = self.conn()?.exec_first(
            format!("{THREAD} WHERE t.id = :id"),
            params! { "seen" => i32::MAX, "id" => id },
        )?;
        row.map(|row| thread(Columns(row))).transpose()
    }

    fn start_thread(
        &self,
        guild: i32,
        user: i32,
        subject: &str,
        text: &str,
        now: i64,
    ) -> Result<i32, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let written = work.exec_iter(
            "INSERT INTO guilds_forums_threads \
                 (guild_id, opener_id, subject, posts_count, created_at, updated_at) \
             VALUES (?, ?, ?, 1, ?, ?)",
            (guild, user, subject, now, now),
        )?;
        let id = id_of(&written);
        drop(written);
        work.exec_drop(WRITE, (id, user, text, now))?;
        work.exec_drop(COUNT_WRITTEN, (user,))?;
        work.commit()?;
        Ok(id)
    }

    fn write_post(&self, thread: i32, user: i32, text: &str, now: i64) -> Result<i32, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let written = work.exec_iter(WRITE, (thread, user, text, now))?;
        let id = id_of(&written);
        drop(written);
        work.exec_drop(
            "UPDATE guilds_forums_threads SET posts_count = posts_count + 1, updated_at = ? \
             WHERE id = ?",
            (now, thread),
        )?;
        work.exec_drop(COUNT_WRITTEN, (user,))?;
        work.commit()?;
        Ok(id)
    }

    fn set_thread(&self, thread: &Thread) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE guilds_forums_threads SET state = ?, pinned = ?, locked = ? WHERE id = ?",
            (
                thread.condition.number(),
                thread.is_pinned,
                thread.is_locked,
                thread.id,
            ),
        )?)
    }

    fn posts(&self, thread: i32, from: i32, most: i32) -> Result<Vec<Post>, StoreError> {
        let rows = self.conn()?.exec(
            format!("{POST} WHERE c.thread_id = ? ORDER BY c.id LIMIT ?, ?"),
            (thread, from, most),
        )?;
        rows.into_iter()
            .zip(from..)
            .map(|(row, place)| post(Columns(row), place))
            .collect()
    }

    fn post(&self, thread: i32, id: i32) -> Result<Option<Post>, StoreError> {
        let mut conn = self.conn()?;
        let Some(row) = conn.exec_first(
            format!("{POST} WHERE c.thread_id = ? AND c.id = ?"),
            (thread, id),
        )?
        else {
            return Ok(None);
        };
        let place: Option<i32> = conn.exec_first(
            "SELECT COUNT(*) FROM guilds_forums_comments WHERE thread_id = ? AND id < ?",
            (thread, id),
        )?;
        post(Columns(row), place.unwrap_or(0)).map(Some)
    }

    fn set_post(&self, id: i32, condition: Condition, by: i32) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE guilds_forums_comments SET state = ?, admin_id = ? WHERE id = ?",
            (condition.number(), by, id),
        )?)
    }

    fn forum_totals(&self, guild: i32, seen: i64) -> Result<Totals, StoreError> {
        let mut conn = self.conn()?;
        let counts: Option<(i32, i32)> = conn.exec_first(
            "SELECT COUNT(*), CAST(COALESCE(SUM(posts_count), 0) AS SIGNED) \
             FROM guilds_forums_threads WHERE guild_id = ?",
            (guild,),
        )?;
        let (threads, posts) = counts.unwrap_or_default();
        let unread: Option<i32> = conn.exec_first(
            "SELECT COUNT(*) FROM guilds_forums_comments c \
             JOIN guilds_forums_threads t ON t.id = c.thread_id \
             WHERE t.guild_id = ? AND c.created_at > ?",
            (guild, seen),
        )?;
        // The last in each thread is the one with the highest number, and of those it is the newest.
        let last: Option<(i32, i32, Option<String>, i64)> = conn.exec_first(
            "SELECT c.id, c.user_id, u.username, c.created_at FROM guilds_forums_comments c \
             JOIN (SELECT MAX(c.id) AS id FROM guilds_forums_comments c \
                 JOIN guilds_forums_threads t ON t.id = c.thread_id \
                 WHERE t.guild_id = ? GROUP BY c.thread_id) l ON l.id = c.id \
             LEFT JOIN users u ON u.id = c.user_id ORDER BY c.created_at DESC, c.id DESC LIMIT 1",
            (guild,),
        )?;
        Ok(Totals {
            threads,
            posts,
            unread: unread.unwrap_or(0),
            last: last.map(|(id, user, name, at)| Last {
                id,
                user,
                name: name.unwrap_or_default(),
                at,
            }),
        })
    }

    fn forum_seen(&self, user: i32, guild: i32) -> Result<i64, StoreError> {
        let seen: Option<Option<i64>> = self.conn()?.exec_first(
            "SELECT MAX(timestamp) FROM guild_forum_views WHERE user_id = ? AND guild_id = ?",
            (user, guild),
        )?;
        Ok(seen.flatten().unwrap_or(0))
    }

    fn visit_forum(&self, user: i32, guild: i32, now: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT IGNORE INTO guild_forum_views (user_id, guild_id, timestamp) VALUES (?, ?, ?)",
            (user, guild, now),
        )?)
    }

    fn read_forum(&self, user: i32, guild: i32, now: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO guild_forum_views (user_id, guild_id, timestamp) VALUES (?, ?, ?) \
             ON DUPLICATE KEY UPDATE timestamp = VALUES(timestamp)",
            (user, guild, now),
        )?)
    }

    fn active_forums(&self, since: i64) -> Result<Vec<i32>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT g.id FROM guilds_forums_threads t JOIN guilds g ON g.id = t.guild_id \
             WHERE g.forum = '1' AND t.created_at > ? \
             GROUP BY g.id ORDER BY SUM(t.posts_count) DESC, g.id LIMIT ?",
            (since, MOST_LISTED),
        )?)
    }

    fn visited_forums(&self, since: i64) -> Result<Vec<i32>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT g.id FROM guild_forum_views v JOIN guilds g ON g.id = v.guild_id \
             WHERE v.timestamp > ? AND g.read_forum = 'EVERYONE' \
             GROUP BY g.id ORDER BY COUNT(*) DESC, g.id LIMIT ?",
            (since, MOST_LISTED),
        )?)
    }

    fn forums_of(&self, user: i32) -> Result<Vec<i32>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT DISTINCT g.id FROM guilds_members m JOIN guilds g ON g.id = m.guild_id \
             WHERE m.user_id = ? AND g.forum = '1' ORDER BY g.id",
            (user,),
        )?)
    }

    fn unread_forums(&self, user: i32) -> Result<i32, StoreError> {
        let count: Option<i32> = self.conn()?.exec_first(
            "SELECT COUNT(DISTINCT g.id) FROM guilds_members m \
             JOIN guilds g ON g.id = m.guild_id AND g.forum = '1' \
             JOIN guilds_forums_threads t ON t.guild_id = g.id \
             JOIN guilds_forums_comments c ON c.thread_id = t.id \
             LEFT JOIN (SELECT guild_id, MAX(timestamp) AS seen FROM guild_forum_views \
                 WHERE user_id = ? GROUP BY guild_id) v ON v.guild_id = g.id \
             WHERE m.user_id = ? AND c.created_at > COALESCE(v.seen, 0)",
            (user, user),
        )?;
        Ok(count.unwrap_or(0))
    }
}
