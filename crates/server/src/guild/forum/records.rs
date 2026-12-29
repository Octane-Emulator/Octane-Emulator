//! What the database is asked about forums.

use super::{Condition, Post, Reader, Thread, Totals};
use crate::store::StoreError;

/// What the hotel has to be told, and to keep, about the forums of groups.
pub trait ForumRecords {
    /// Some of the threads of a forum that somebody may see: those that are pinned first, and then
    /// those in which something was written last. What was written after `seen` is unread.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn threads(
        &self,
        guild: i32,
        reader: Reader,
        from: i32,
        seen: i64,
    ) -> Result<Vec<Thread>, StoreError>;

    /// A thread, if there is such a one. What was written in it after `seen` is unread.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn thread(&self, id: i32, seen: i64) -> Result<Option<Thread>, StoreError>;

    /// Has somebody start a thread, and gives back its number.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, and then nothing of it is so.
    fn start_thread(
        &self,
        guild: i32,
        user: i32,
        subject: &str,
        text: &str,
        now: i64,
    ) -> Result<i32, StoreError>;

    /// Has somebody write something in a thread, and gives back its number.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, and then nothing of it is so.
    fn write_post(&self, thread: i32, user: i32, text: &str, now: i64) -> Result<i32, StoreError>;

    /// Writes down how a thread is, who says so, and whether it is pinned and locked.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_thread(&self, thread: &Thread) -> Result<(), StoreError>;

    /// Some of what is written in a thread, the oldest first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn posts(&self, thread: i32, from: i32, most: i32) -> Result<Vec<Post>, StoreError>;

    /// Something that is written in a thread.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn post(&self, thread: i32, id: i32) -> Result<Option<Post>, StoreError>;

    /// Writes down how something that was written is, and who says so.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn set_post(&self, id: i32, condition: Condition, by: i32) -> Result<(), StoreError>;

    /// How much there is in a forum that somebody may see. What was written after `seen` is unread.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn forum_totals(&self, guild: i32, reader: Reader, seen: i64) -> Result<Totals, StoreError>;

    /// Until when somebody has read a forum, or 0.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn forum_seen(&self, user: i32, guild: i32) -> Result<i64, StoreError>;

    /// Somebody is in a forum. They have read nothing of it by that.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn visit_forum(&self, user: i32, guild: i32, now: i64) -> Result<(), StoreError>;

    /// Somebody has read a forum until then. If they had read more of it, that stays so.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn read_forum(&self, user: i32, guild: i32, until: i64) -> Result<(), StoreError>;

    /// When something was written, if it is in the forum of this group.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn written_at(&self, guild: i32, post: i32) -> Result<Option<i64>, StoreError>;

    /// The groups whose forum everybody may read and in which the most was written since then, but for what is hidden.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn active_forums(&self, since: i64) -> Result<Vec<i32>, StoreError>;

    /// The groups whose forum everybody may read and most have been in since then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn visited_forums(&self, since: i64) -> Result<Vec<i32>, StoreError>;

    /// The groups with a forum that somebody is in. The one in which something was written last comes first.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn forums_of(&self, user: i32) -> Result<Vec<i32>, StoreError>;

    /// In how many of those something is that they have not read, and may.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn unread_forums(&self, user: i32, is_staff: bool) -> Result<i32, StoreError>;
}
