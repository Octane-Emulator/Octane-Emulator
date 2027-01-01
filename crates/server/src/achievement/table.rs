//! Achievements, and how far everybody is, in the database.

use std::collections::BTreeMap;

use mysql::{Row, Transaction, TxOpts};
use octane_persistence::{PooledConn, Prepared};

use super::{Achievement, Advance, Badge, Due, Level, Payment, Progress, Step, Worn};
use crate::purse::table::book_within;
use crate::purse::{Booking, Currency, Verdict};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// Everything there is to achieve.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<Achievement>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        "SELECT id, name, category, level, reward_amount, reward_type, points, progress_needed, \
             state, display_method, subcategory \
         FROM achievements ORDER BY name, level",
        (),
    )?;
    let mut achievements: BTreeMap<String, Achievement> = BTreeMap::new();
    for row in rows {
        let mut row = Columns(row);
        let level = Level {
            level: row.get("level")?,
            reward: row.get("reward_amount")?,
            currency: Currency::new(row.get("reward_type")?),
            points: row.get_or("points", 0)?,
            needed: row.get("progress_needed")?,
        };
        let (id, name): (i32, String) = (row.get("id")?, row.get("name")?);
        let category: String = row.get("category")?;
        let achievement = achievements
            .entry(name.clone())
            .or_insert_with(|| Achievement {
                id,
                name,
                category: category.to_lowercase(),
                subcategory: String::new(),
                state: 1,
                display: 0,
                levels: BTreeMap::new(),
            });
        // What holds for all of it is what its last level says.
        achievement.state = row.get("state")?;
        achievement.display = row.get("display_method")?;
        achievement.subcategory = row.get("subcategory")?;
        achievement.levels.insert(level.level, level);
    }
    Ok(achievements.into_values().collect())
}

/// How far somebody is, whose own row says this of the days they come and how long they stay.
pub(crate) fn progress(
    conn: &mut Conn,
    user: i32,
    (days_in_a_row, seconds_here): (i32, i64),
) -> Result<Progress, StoreError> {
    let of: Vec<(String, i32)> = conn.exec(
        "SELECT achievement_name, progress FROM users_achievements WHERE user_id = ?",
        (user,),
    )?;
    Ok(Progress {
        of: of.into_iter().collect(),
        waiting: conn.exec(
            "SELECT achievement_id FROM users_achievements_queue WHERE user_id = ? AND amount > 0",
            (user,),
        )?,
        days_in_a_row,
        seconds_here,
    })
}

/// Gets somebody further, with all that comes of it, or nothing of it. `None` when it comes to nothing.
pub(crate) fn achieve(
    conn: &mut Conn,
    user: i32,
    achievement: &Achievement,
    due: Due,
) -> Result<Option<Advance>, StoreError> {
    let mut tx = conn.transaction(TxOpts::default())?;
    // Everything that touches somebody's money or badges waits here for the one before.
    let known: Option<i32> =
        tx.exec_first("SELECT id FROM users WHERE id = ? FOR UPDATE", (user,))?;
    if known.is_none() {
        return Ok(None);
    }
    let before: Option<i32> = tx.exec_first(
        "SELECT progress FROM users_achievements WHERE user_id = ? AND achievement_name = ? \
         ORDER BY progress DESC LIMIT 1 FOR UPDATE",
        (user, &achievement.name),
    )?;
    let before = before.unwrap_or(0).max(0);
    let by = match due {
        Due::Now(Step::By(by)) => by,
        Due::Now(Step::UpTo(to)) => to.saturating_sub(before),
        Due::Waiting => take_waiting(&mut tx, user, achievement.id)?,
    };
    let Some((progress, levels)) = achievement.advance(before, by) else {
        tx.commit()?;
        return Ok(None);
    };
    keep(&mut tx, user, &achievement.name, progress)?;
    let Some(paid) = pay(&mut tx, user, achievement, &levels)? else {
        tx.rollback()?;
        return Ok(None);
    };
    let honours = match levels.last() {
        Some(highest) => Some(honour(&mut tx, user, achievement, &levels, highest)?),
        None => None,
    };
    tx.commit()?;
    Ok(Some(Advance {
        progress,
        levels,
        paid,
        honours,
    }))
}

/// How much was done for somebody while they were away, which does not wait for them any more.
fn take_waiting(tx: &mut Work<'_>, user: i32, achievement: i32) -> Result<i32, StoreError> {
    let amount: Option<i32> = tx.exec_first(
        "SELECT amount FROM users_achievements_queue WHERE user_id = ? AND achievement_id = ? \
         FOR UPDATE",
        (user, achievement),
    )?;
    tx.exec_drop(
        "UPDATE users_achievements_queue SET amount = 0 WHERE user_id = ? AND achievement_id = ?",
        (user, achievement),
    )?;
    Ok(amount.unwrap_or(0))
}

/// Writes down how far somebody is.
fn keep(tx: &mut Work<'_>, user: i32, name: &str, progress: i32) -> Result<(), StoreError> {
    tx.exec_drop(
        "INSERT INTO users_achievements (user_id, achievement_name, progress) VALUES (?, ?, ?) \
         ON DUPLICATE KEY UPDATE progress = VALUES(progress)",
        (user, name, progress),
    )?;
    Ok(())
}

/// Pays somebody for the levels they have got to, each once for good. `None` when one cannot be paid.
fn pay(
    tx: &mut Work<'_>,
    user: i32,
    achievement: &Achievement,
    levels: &[Level],
) -> Result<Option<Vec<Payment>>, StoreError> {
    let mut bookings = Vec::new();
    for level in levels.iter().filter(|level| level.reward > 0) {
        let name = format!("achievement:{user}:{}:{}", achievement.id, level.level);
        let is_paid: Option<i32> = tx.exec_first(
            "SELECT 1 FROM logs_economy WHERE operation_id = ? LIMIT 1",
            (&name,),
        )?;
        if is_paid.is_none() {
            let (currency, reward) = (level.currency, level.reward);
            let what_for = &achievement.name;
            bookings.push(Booking::for_level(user, name, (currency, reward), what_for));
        }
    }
    if bookings.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let lines = match book_within(tx, &bookings)? {
        Verdict::Done(lines) => lines,
        Verdict::Refused(_) => {
            tracing::error!(user, name = achievement.name, "a level cannot be paid");
            return Ok(None);
        }
    };
    let paid = bookings.iter().zip(lines);
    let paid = paid.map(|(booking, line)| (booking.currency, booking.amount, line));
    Ok(Some(paid.collect()))
}

/// Gives somebody the points for these levels, and the badge for the highest of them.
fn honour(
    tx: &mut Work<'_>,
    user: i32,
    achievement: &Achievement,
    levels: &[Level],
    highest: &Level,
) -> Result<(i32, Badge), StoreError> {
    let points = levels.iter().map(|level| level.points);
    let points = points.fold(0, i32::saturating_add);
    tx.exec_drop(
        "UPDATE users_settings \
         SET achievement_score = LEAST(CAST(achievement_score AS SIGNED) + ?, 2147483647) \
         WHERE user_id = ?",
        (points, user),
    )?;
    let score: Option<i32> = tx.exec_first(
        "SELECT achievement_score FROM users_settings WHERE user_id = ? LIMIT 1",
        (user,),
    )?;
    Ok((
        score.unwrap_or(0),
        pin_on(tx, user, achievement, highest.level)?,
    ))
}

/// Has somebody have the badge of a level in place of all they have of the same achievement. One of a higher level,
/// which somebody has given them, they keep.
fn pin_on(
    tx: &mut Work<'_>,
    user: i32,
    achievement: &Achievement,
    level: i32,
) -> Result<Badge, StoreError> {
    let badges: Vec<(i32, String, i32)> = tx.exec(
        "SELECT id, badge_code, slot_id FROM users_badges WHERE user_id = ? ORDER BY id FOR UPDATE",
        (user,),
    )?;
    let mut had = badges
        .into_iter()
        .filter_map(|(id, code, slot)| Some((id, achievement.level_of(&code)?, slot)));
    let first = had.next();
    let mut level = level.max(first.map_or(0, |(_, level, _)| level));
    let mut slot = first.map_or(0, |(_, _, slot)| slot);
    for (id, its_level, its_slot) in had {
        level = level.max(its_level);
        if slot == 0 {
            slot = its_slot;
        }
        tx.exec_drop("DELETE FROM users_badges WHERE id = ?", (id,))?;
    }
    let code = achievement.badge(level);
    let id = if let Some((id, ..)) = first {
        tx.exec_drop(
            "UPDATE users_badges SET badge_code = ?, slot_id = ? WHERE id = ?",
            (&code, slot, id),
        )?;
        id
    } else {
        let made = tx.exec_iter(
            "INSERT INTO users_badges (user_id, badge_code, slot_id) VALUES (?, ?, ?)",
            (user, &code, slot),
        )?;
        let id = made.last_insert_id().unwrap_or_default();
        i32::try_from(id).unwrap_or(i32::MAX)
    };
    let worn = if slot > 0 {
        worn(tx, user)?
    } else {
        Vec::new()
    };
    let owners: Option<i32> = tx.exec_first(
        "SELECT COUNT(DISTINCT user_id) FROM users_badges WHERE badge_code = ?",
        (&code,),
    )?;
    Ok(Badge {
        id,
        code,
        owners: owners.unwrap_or(1),
        worn,
    })
}

/// The badges somebody wears.
fn worn(tx: &mut Work<'_>, user: i32) -> Result<Vec<Worn>, StoreError> {
    let badges: Vec<(i32, String, i32)> = tx.exec(
        "SELECT b.slot_id, b.badge_code, \
             (SELECT COUNT(DISTINCT o.user_id) FROM users_badges o WHERE o.badge_code = b.badge_code) \
         FROM users_badges b WHERE b.user_id = ? AND b.slot_id <> 0 ORDER BY b.slot_id, b.id",
        (user,),
    )?;
    let worn = |(slot, code, owners)| Worn { slot, code, owners };
    Ok(badges.into_iter().map(worn).collect())
}

/// Has what was done for somebody who is away wait for them.
pub(crate) fn put_by(
    conn: &mut Conn,
    user: i32,
    achievement: &Achievement,
    step: Step,
) -> Result<(), StoreError> {
    match step {
        Step::By(by) if by > 0 => conn.exec_drop(
            "INSERT INTO users_achievements_queue (user_id, achievement_id, amount) \
             VALUES (?, ?, ?) \
             ON DUPLICATE KEY UPDATE amount = LEAST(2147483647, CAST(amount AS SIGNED) + ?)",
            (user, achievement.id, by, by),
        )?,
        Step::UpTo(to) => {
            let progress: Option<i32> = conn.exec_first(
                "SELECT progress FROM users_achievements \
                 WHERE user_id = ? AND achievement_name = ? LIMIT 1",
                (user, &achievement.name),
            )?;
            let left = to.saturating_sub(progress.unwrap_or(0).max(0));
            if left > 0 {
                conn.exec_drop(
                    "INSERT INTO users_achievements_queue (user_id, achievement_id, amount) \
                     VALUES (?, ?, ?) ON DUPLICATE KEY UPDATE amount = GREATEST(amount, ?)",
                    (user, achievement.id, left, left),
                )?;
            }
        }
        Step::By(_) => {}
    }
    Ok(())
}

/// Writes down on how many days in a row somebody has come.
pub(crate) fn keep_days(conn: &mut Conn, user: i32, days: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE users_settings SET login_streak = ? WHERE user_id = ?",
        (days, user),
    )?)
}
