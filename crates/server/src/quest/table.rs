//! Quests in the database.

use mysql::{Row, Transaction, TxOpts};
use octane_game::{Goal, OpenTo};
use octane_persistence::{PooledConn, Prepared};

use super::{Completion, Pursuit, Pursuits, Quest, Rewards};
use crate::campaign::{Schedule, Window};
use crate::purse::table::book_within;
use crate::purse::{Currency, Verdict};
use crate::shop::till::award;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// Writes down how far somebody is with a quest.
const KEEP: &str = "INSERT INTO users_quests (user_id, quest_id, progress, accepted, accepted_at, completed_at) \
     VALUES (?, ?, ?, ?, ?, ?) \
     ON DUPLICATE KEY UPDATE progress = VALUES(progress), accepted = VALUES(accepted), \
         accepted_at = VALUES(accepted_at), completed_at = VALUES(completed_at)";

fn read_kept(row: (i32, bool, i64, i64)) -> Pursuit {
    let (progress, is_accepted, accepted_at, completed_at) = row;
    Pursuit {
        progress,
        is_accepted,
        accepted_at,
        completed_at,
    }
}

/// Whether somebody has completed a quest already, whatever the hotel thinks: whoever comes back quickly can be let in
/// before it is written down.
fn is_done(
    work: &mut Prepared<Transaction<'_>>,
    user: i32,
    (quest, is_daily): (i32, bool),
    how: Pursuit,
) -> Result<bool, StoreError> {
    let before = work.exec_first(
        "SELECT progress, accepted, accepted_at, completed_at FROM users_quests \
         WHERE user_id = ? AND quest_id = ? FOR UPDATE",
        (user, quest),
    )?;
    Ok(before.is_some_and(|before| read_kept(before).stands_against(how, is_daily)))
}

/// All that people can take, without those for something nobody knows and those of campaigns that are off.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<Quest>, StoreError> {
    // Not every hotel has the columns that say when a quest is there.
    let rows: Vec<Row> = conn.exec(
        "SELECT * FROM quests WHERE enabled = 1 ORDER BY campaign_code, sort_order, id",
        (),
    )?;
    let schedule = crate::campaign::table::all(conn)?;
    let quests = rows
        .into_iter()
        .map(|row| read(&mut Columns(row), &schedule));
    quests.filter_map(Result::transpose).collect()
}

/// When a quest is there, or `None` while its campaign is off.
fn time_of(quest: &Quest, schedule: &Schedule) -> Option<Window> {
    let own = Window {
        starts_at: quest.starts_at,
        ends_at: quest.ends_at,
    };
    let campaign = if quest.lasts > 0 {
        schedule.of_season(&quest.campaign)
    } else {
        schedule.of(&quest.campaign)
    };
    campaign.map_or(Some(own), |campaign| campaign.limit(own))
}

fn read(row: &mut Columns, schedule: &Schedule) -> Result<Option<Quest>, StoreError> {
    let id = row.get("id")?;
    let goal: String = row.get_or("goal_type", String::new())?;
    let Some(goal) = Goal::named(&goal) else {
        tracing::warn!(
            quest = id,
            goal,
            "nobody can take this quest: its goal is not known"
        );
        return Ok(None);
    };
    // Only those that are there for wired say what rooms may do something about them.
    let open_to = match goal {
        Goal::Wired => OpenTo::named(&row.get_or("goal_data", String::new())?),
        _ => OpenTo::None,
    };
    let mut time = |column| {
        if row.has(column) {
            row.get_or(column, 0_i64)
        } else {
            Ok(0)
        }
    };
    let (starts_at, ends_at) = (time("starts_at")?, time("ends_at")?);
    let quest = Quest {
        id,
        campaign: row.get_or("campaign_code", String::new())?,
        code: row.get_or("code", String::new())?,
        chain: row.get_or("chain_code", String::new())?,
        order: row.get("sort_order")?,
        goal,
        needed: row.get::<i32>("goal_count")?.max(1),
        currency: Currency::new(row.get("reward_type")?),
        reward: row.get("reward_amount")?,
        badge: row.get_or("reward_badge", String::new())?,
        is_easy: row.flag("easy")?,
        is_daily: row.flag("daily")?,
        lasts: row.get("seasonal_seconds")?,
        page: row.get_or("catalog_page_name", String::new())?,
        image: row.get_or("image_version", String::new())?,
        starts_at,
        ends_at,
        open_to,
    };
    Ok(time_of(&quest, schedule).map(|window| Quest {
        starts_at: window.starts_at,
        ends_at: window.ends_at,
        ..quest
    }))
}

/// How far somebody is with the quests they have taken.
pub(crate) fn of(conn: &mut Conn, user: i32) -> Result<Pursuits, StoreError> {
    let rows: Vec<(i32, i32, bool, i64, i64)> = conn.exec(
        "SELECT quest_id, progress, accepted, accepted_at, completed_at \
         FROM users_quests WHERE user_id = ?",
        (user,),
    )?;
    let rows = rows.into_iter();
    let pursuits = rows.map(
        |(quest, progress, is_accepted, accepted_at, completed_at)| {
            let kept = (progress, is_accepted, accepted_at, completed_at);
            (quest, read_kept(kept))
        },
    );
    Ok(Pursuits(pursuits.collect()))
}

const fn kept(user: i32, quest: i32, how: Pursuit) -> (i32, i32, i32, bool, i64, i64) {
    (
        user,
        quest,
        how.progress,
        how.is_accepted,
        how.accepted_at,
        how.completed_at,
    )
}

/// Writes down how far somebody is with a quest, unless they have completed it.
pub(crate) fn keep(
    conn: &mut Conn,
    user: i32,
    which: (i32, bool),
    how: Pursuit,
) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    if !is_done(&mut work, user, which, how)? {
        work.exec_drop(KEEP, kept(user, which.0, how))?;
    }
    work.commit()?;
    Ok(())
}

/// Writes down that somebody has completed a quest, and gives them all there is for it. `None`, and nothing of it, when they
/// cannot be paid. Whoever has completed it before gets nothing.
pub(crate) fn complete(conn: &mut Conn, done: &Completion) -> Result<Option<Rewards>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut rewards = Rewards::default();
    let which = (done.quest, done.is_daily);
    if is_done(&mut work, done.user, which, done.pursuit)? {
        rewards.was_done = true;
        return Ok(Some(rewards));
    }
    if let Some(pay) = &done.pay {
        let verdict = book_within(&mut work, std::slice::from_ref(pay))?;
        if matches!(verdict, Verdict::Refused(_)) {
            work.rollback()?;
            return Ok(None);
        }
        rewards.paid = verdict.first();
    }
    work.exec_drop(KEEP, kept(done.user, done.quest, done.pursuit))?;
    if !done.badge.trim().is_empty() {
        rewards.badge = award(&mut work, done.user, &done.badge)?;
    }
    work.commit()?;
    Ok(Some(rewards))
}
