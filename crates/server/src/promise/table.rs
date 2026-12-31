//! Promises in the database.

use mysql::prelude::Queryable;
use mysql::{Row, Transaction, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::{Kept, Look, Promise, Seen};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

fn on<C: Queryable>(conn: &mut Prepared<C>, item: i32) -> Result<Option<Promise>, StoreError> {
    let row: Option<Row> = conn.exec_first(
        "SELECT item_id, user_id, achievement_id, target_level, badge_code, started_at, ends_at, \
             completed_at \
         FROM achievement_resolutions WHERE item_id = ? LIMIT 1",
        (item,),
    )?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut row = Columns(row);
    Ok(Some(Promise {
        item: row.get("item_id")?,
        user: row.get("user_id")?,
        achievement: row.get("achievement_id")?,
        level: row.get("target_level")?,
        badge: row.get("badge_code")?,
        since: row.get("started_at")?,
        until: row.get("ends_at")?,
        kept_at: row.get("completed_at")?,
    }))
}

/// The achievements somebody has promised to get further with, and still can in time. Promises on statues they do not have
/// any more are forgotten.
fn open(work: &mut Work<'_>, user: i32, now: i64) -> Result<Vec<i32>, StoreError> {
    work.exec_drop(
        "DELETE r FROM achievement_resolutions r LEFT JOIN items i ON i.id = r.item_id \
         WHERE r.user_id = ? AND (i.id IS NULL OR i.user_id <> r.user_id)",
        (user,),
    )?;
    Ok(work.exec(
        "SELECT achievement_id FROM achievement_resolutions \
         WHERE user_id = ? AND completed_at = 0 AND ends_at > ?",
        (user, now),
    )?)
}

fn forget<C: Queryable>(conn: &mut Prepared<C>, item: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM achievement_resolutions WHERE item_id = ?",
        (item,),
    )?)
}

/// What is on a statue. A promise of somebody else or one that is too late to keep is forgotten, the one somebody makes is
/// written down if there is no other, and one they have kept is so from now on.
pub(crate) fn see(conn: &mut Conn, look: &Look) -> Result<Seen, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut promise = on(&mut work, look.item)?;
    if promise
        .as_ref()
        .is_some_and(|promise| promise.user != look.user || promise.is_broken(look.now))
    {
        forget(&mut work, look.item)?;
        promise = None;
    }
    let mut taken = Vec::new();
    if promise.is_none() {
        taken = open(&mut work, look.user, look.now)?;
        let new = look.promise.as_ref();
        if let Some(new) = new.filter(|new| !taken.contains(&new.achievement)) {
            work.exec_drop(
                "REPLACE INTO achievement_resolutions \
                     (item_id, user_id, achievement_id, target_level, badge_code, started_at, \
                      ends_at, completed_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, 0)",
                (
                    new.item,
                    new.user,
                    new.achievement,
                    new.level,
                    &new.badge,
                    new.since,
                    new.until,
                ),
            )?;
            promise = Some(new.clone());
        }
    }
    let seen = match promise {
        Some(mut promise) => {
            let at = look.levels.get(&promise.achievement);
            if !promise.is_kept() && at.is_some_and(|at| *at >= promise.level) {
                promise.kept_at = look.now;
                keep(&mut work, promise.item, look.now)?;
            }
            Seen::Promise(promise)
        }
        None => Seen::Nothing(taken),
    };
    work.commit()?;
    Ok(seen)
}

fn keep<C: Queryable>(conn: &mut Prepared<C>, item: i32, now: i64) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE achievement_resolutions SET completed_at = ? \
         WHERE item_id = ? AND completed_at = 0",
        (now, item),
    )?)
}

/// Forgets what is promised on a statue, and says whether there was anything. What was kept stays.
pub(crate) fn take_back(conn: &mut Conn, item: i32) -> Result<bool, StoreError> {
    let gone = conn.exec_iter(
        "DELETE FROM achievement_resolutions WHERE item_id = ? AND completed_at = 0",
        (item,),
    )?;
    Ok(gone.affected_rows() > 0)
}

/// Somebody has got to a level of an achievement: the promises they have kept by that.
pub(crate) fn kept(
    conn: &mut Conn,
    (user, achievement, level): (i32, i32, i32),
    now: i64,
) -> Result<Vec<Kept>, StoreError> {
    let items: Vec<i32> = conn.exec(
        "SELECT item_id FROM achievement_resolutions \
         WHERE user_id = ? AND achievement_id = ? AND completed_at = 0 AND target_level <= ? \
             AND ends_at > ?",
        (user, achievement, level, now),
    )?;
    let mut all = Vec::new();
    for item in items {
        keep(conn, item, now)?;
        let statue: Option<(i32, i32)> =
            conn.exec_first("SELECT item_id, room_id FROM items WHERE id = ?", (item,))?;
        if let (Some(promise), Some((article, room))) = (on(conn, item)?, statue) {
            all.push(Kept {
                promise,
                article,
                room,
            });
        }
    }
    Ok(all)
}

/// Writes down what is on a statue that is in no room that is open.
pub(crate) fn engrave<C: Queryable>(
    conn: &mut Prepared<C>,
    item: i32,
    state: &str,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE items SET extra_data = ? WHERE id = ?",
        (state, item),
    )?)
}

/// Somebody else has this statue from now on, for whom nothing is promised. What was kept stays on it.
pub(crate) fn hand_on<C: Queryable>(
    conn: &mut Prepared<C>,
    item: i32,
    state: Option<&str>,
) -> Result<(), StoreError> {
    forget(conn, item)?;
    state.map_or(Ok(()), |state| engrave(conn, item, state))
}
