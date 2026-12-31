//! Reward tracks in the database.

use std::collections::BTreeMap;

use mysql::{Row, Transaction, TxOpts, params};
use octane_game::Goal;
use octane_persistence::{PooledConn, Prepared};

use super::edit::{Edit, Form};
use super::{Journey, Journeys, Level, Paid, Premium, Prize, Task, Times, Track};
use crate::campaign::Schedule;
use crate::pet::Fauna;
use crate::prize::table::{hand_out, unbooked};
use crate::prize::{Present, Reward};
use crate::purse::table::book_within;
use crate::purse::{Booking, Verdict};
use crate::shop::Receipt;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// A prize as it is stored: its track, what it goes by, how many points it takes, its picture, the sort of thing it is, which,
/// how much of it, whether it is for those who have paid, and its place.
type PrizeRow = (String, String, i32, i32, String, String, i32, bool, i32);

/// All there are, those that are not on as well, with everything that is on them.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<Track>, StoreError> {
    let rows: Vec<Row> = conn.exec("SELECT * FROM reward_tracks ORDER BY sort_order, id", ())?;
    let schedule = crate::campaign::table::all(conn)?;
    let mut tracks = Vec::with_capacity(rows.len());
    for row in rows {
        tracks.push(read(&mut Columns(row), &schedule)?);
    }
    let mut places: BTreeMap<String, usize> = BTreeMap::new();
    for (place, track) in tracks.iter().enumerate() {
        places.insert(track.id.clone(), place);
    }
    let mut add = |name: &str, put: &mut dyn FnMut(&mut Track)| {
        let place = places.get(name).copied();
        if let Some(track) = place.and_then(|place| tracks.get_mut(place)) {
            put(track);
        }
    };

    let tasks: Vec<(String, String, String, String, bool, i32)> = conn.exec(
        "SELECT track_id, id, action_type, parameter, premium, sort_order FROM reward_track_tasks \
         ORDER BY sort_order, id",
        (),
    )?;
    for (track, id, action, detail, is_premium, order) in tasks {
        let task = Task {
            id,
            goal: Goal::named(&action),
            action,
            detail,
            is_premium,
            order,
            levels: Vec::new(),
        };
        add(&track, &mut |track| track.tasks.push(task.clone()));
    }
    let levels: Vec<(String, String, i32, i32, bool)> = conn.exec(
        "SELECT track_id, task_id, required_count, points_reward, premium \
         FROM reward_track_task_levels ORDER BY track_id, task_id, level",
        (),
    )?;
    for (track, task, needed, points, is_premium) in levels {
        add(&track, &mut |track| {
            if let Some(task) = track.tasks.iter_mut().find(|known| known.id == task) {
                task.levels.push(Level {
                    needed,
                    points,
                    is_premium,
                });
            }
        });
    }
    let prizes: Vec<PrizeRow> = conn.exec(
        "SELECT track_id, id, required_points, product_item_type_id, reward_type, extra_params, \
             reward_amount, premium, sort_order \
         FROM reward_track_prizes ORDER BY required_points, sort_order, id",
        (),
    )?;
    for (track, id, needed, picture, kind, extra, amount, is_premium, order) in prizes {
        let prize = Prize {
            id,
            needed,
            picture,
            reward: Reward {
                kind,
                extra,
                amount,
            },
            is_premium,
            order,
        };
        add(&track, &mut |track| track.prizes.push(prize.clone()));
    }
    let texts: Vec<(String, String, String)> = conn.exec(
        "SELECT track_id, text_key, value FROM reward_track_texts",
        (),
    )?;
    for (track, name, text) in texts {
        add(&track, &mut |track| {
            track.texts.insert(name.clone(), text.clone());
        });
    }
    Ok(tracks.into_iter().map(Track::sorted).collect())
}

fn read(row: &mut Columns, schedule: &Schedule) -> Result<Track, StoreError> {
    let theme: String = row.get("theme")?;
    // Not every hotel has the column that says which campaign a track belongs to.
    let campaign = if row.has("campaign_code") {
        row.get_or("campaign_code", String::new())?
    } else {
        String::new()
    };
    Ok(Track {
        id: row.get("id")?,
        theme: if theme.trim().is_empty() {
            "blue".to_owned()
        } else {
            theme
        },
        order: row.get("sort_order")?,
        starts_at: row.get("starts_at")?,
        ends_at: row.get("ends_at")?,
        campaign: schedule.of(&campaign),
        has_premium: row.flag("has_premium")?,
        premium: Premium {
            boost: row.get("premium_task_points_boost")?,
            at_once: row.get("premium_instant_points")?,
            diamonds: row.get("premium_cost_diamonds")?,
            credits: row.get("premium_cost_credits")?,
        },
        made_at: row.get("created_ms")?,
        is_on: row.flag("enabled")?,
        ..Track::default()
    })
}

/// How many people have taken each prize, by the track and the prize.
pub(crate) fn taken(conn: &mut Conn) -> Result<BTreeMap<(String, String), i32>, StoreError> {
    let rows: Vec<(String, String, i32)> = conn.exec(
        "SELECT track_id, prize_id, COUNT(*) FROM users_reward_track_prizes \
         GROUP BY track_id, prize_id",
        (),
    )?;
    let taken = rows.into_iter();
    Ok(taken
        .map(|(track, prize, count)| ((track, prize), count))
        .collect())
}

/// How far somebody is on all tracks.
pub(crate) fn of(conn: &mut Conn, user: i32) -> Result<Journeys, StoreError> {
    let mut journeys = Journeys::default();
    let rows: Vec<(String, i32, bool)> = conn.exec(
        "SELECT track_id, points, premium FROM users_reward_tracks WHERE user_id = ?",
        (user,),
    )?;
    for (track, points, has_paid) in rows {
        let journey = Journey {
            points: points.max(0),
            has_paid,
            ..Journey::default()
        };
        journeys.0.insert(track, journey);
    }
    let rows: Vec<(String, String, i32, i32)> = conn.exec(
        "SELECT track_id, task_id, progress_count, peak_count FROM users_reward_track_tasks \
         WHERE user_id = ?",
        (user,),
    )?;
    for (track, task, now, most) in rows {
        let now = now.max(0);
        let times = Times {
            now,
            most: most.max(now),
        };
        journeys.on_mut(&track).times.insert(task, times);
    }
    let rows: Vec<(String, String)> = conn.exec(
        "SELECT track_id, prize_id FROM users_reward_track_prizes WHERE user_id = ?",
        (user,),
    )?;
    for (track, prize) in rows {
        journeys.on_mut(&track).taken.insert(prize);
    }
    Ok(journeys)
}

/// Writes down how many points somebody has on a track, and whether they have paid for more of it. Nobody loses that, nor
/// the points that came with it if whoever writes this does not know of them yet.
pub(crate) fn keep_points(
    conn: &mut Conn,
    user: i32,
    track: &str,
    points: i32,
    has_paid: bool,
) -> Result<(), StoreError> {
    conn.exec_drop(
        "INSERT INTO users_reward_tracks (user_id, track_id, points, premium) VALUES (?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE \
             points = IF(premium > VALUES(premium), GREATEST(points, VALUES(points)), VALUES(points)), \
             premium = GREATEST(premium, VALUES(premium))",
        (user, track, points, has_paid),
    )?;
    Ok(())
}

/// Writes down how often somebody has done a task of a track.
pub(crate) fn keep_times(
    conn: &mut Conn,
    user: i32,
    (track, task): (&str, &str),
    times: Times,
) -> Result<(), StoreError> {
    conn.exec_drop(
        "INSERT INTO users_reward_track_tasks (user_id, track_id, task_id, progress_count, peak_count) \
         VALUES (?, ?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE progress_count = VALUES(progress_count), \
             peak_count = GREATEST(peak_count, VALUES(peak_count))",
        (user, track, task, times.now, times.most),
    )?;
    Ok(())
}

/// Gives somebody a prize of a track, unless they have had it, or has it wait for them. `None`, and nothing of it, when they
/// have, or neither can be.
pub(crate) fn claim(
    conn: &mut Conn,
    present: &Present,
    (track, prize): (&str, &str),
    fauna: &Fauna,
    now: i64,
) -> Result<Option<Receipt>, StoreError> {
    hand_out(conn, present, fauna, now, |work| {
        let taken = work.exec_iter(
            "INSERT IGNORE INTO users_reward_track_prizes (user_id, track_id, prize_id, claimed_at) \
             VALUES (?, ?, ?, ?)",
            (present.user, track, prize, now),
        )?;
        Ok(taken.affected_rows() == 1)
    })
}

/// Takes what more of a track costs from somebody and lets them have it, with the points there are for that, or neither.
pub(crate) fn upgrade(
    conn: &mut Conn,
    user: i32,
    track: &str,
    price: &[Booking],
    points: i32,
) -> Result<Paid, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let has_paid: Option<bool> = work.exec_first(
        "SELECT premium FROM users_reward_tracks WHERE user_id = ? AND track_id = ? FOR UPDATE",
        (user, track),
    )?;
    if has_paid == Some(true) {
        work.rollback()?;
        return Ok(Paid::Had);
    }
    // What they have paid without getting it they do not pay again.
    let price = unbooked(&mut work, price)?;
    let Verdict::Done(lines) = book_within(&mut work, &price)? else {
        work.rollback()?;
        return Ok(Paid::TooPoor);
    };
    work.exec_drop(
        "INSERT INTO users_reward_tracks (user_id, track_id, points, premium) VALUES (?, ?, ?, 1) \
         ON DUPLICATE KEY UPDATE points = points + VALUES(points), premium = 1",
        (user, track, points),
    )?;
    work.commit()?;
    let paid = price.iter().zip(lines);
    let paid = paid.map(|(booking, line)| (booking.currency, booking.amount, line));
    Ok(Paid::Done(paid.collect()))
}

/// Changes something. Says whether a task is another one from now on, so that what anybody has done for it no longer counts.
/// `now` is in thousandths of a second.
pub(crate) fn edit(conn: &mut Conn, edit: &Edit, now: i64) -> Result<bool, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let mut is_another = false;
    match edit {
        Edit::Track(form) => save_track(&mut work, form, now)?,
        Edit::Task(track, task) => is_another = save_task(&mut work, track, task)?,
        Edit::Prize(track, prize) => save_prize(&mut work, track, prize)?,
        Edit::Texts(track, texts) => {
            work.exec_drop(
                "DELETE FROM reward_track_texts WHERE track_id = ?",
                (track,),
            )?;
            for (name, text) in texts.iter().filter(|(_, text)| !text.trim().is_empty()) {
                work.exec_drop(
                    "INSERT INTO reward_track_texts (track_id, text_key, value) VALUES (?, ?, ?)",
                    (track, name, text),
                )?;
            }
        }
        Edit::Delete { what, track, id } => delete(&mut work, what, track, id)?,
    }
    work.commit()?;
    Ok(is_another)
}

fn save_track(work: &mut Work<'_>, form: &Form, now: i64) -> Result<(), StoreError> {
    work.exec_drop(
        "INSERT INTO reward_tracks (id, theme, sort_order, starts_at, ends_at, has_premium, \
             premium_task_points_boost, premium_instant_points, premium_cost_diamonds, \
             premium_cost_credits, enabled, created_ms) \
         VALUES (:id, :theme, :order, :starts_at, :ends_at, :has_premium, :boost, :at_once, \
             :diamonds, :credits, :is_on, :now) \
         ON DUPLICATE KEY UPDATE theme = VALUES(theme), sort_order = VALUES(sort_order), \
             starts_at = VALUES(starts_at), ends_at = VALUES(ends_at), \
             has_premium = VALUES(has_premium), \
             premium_task_points_boost = VALUES(premium_task_points_boost), \
             premium_instant_points = VALUES(premium_instant_points), \
             premium_cost_diamonds = VALUES(premium_cost_diamonds), \
             premium_cost_credits = VALUES(premium_cost_credits), enabled = VALUES(enabled)",
        params! {
            "id" => &form.id,
            "theme" => &form.theme,
            "order" => form.order,
            "starts_at" => form.starts_at,
            "ends_at" => form.ends_at,
            "has_premium" => form.has_premium,
            "boost" => f64::from(form.boost) / 100.0,
            "at_once" => form.at_once,
            "diamonds" => form.diamonds,
            "credits" => form.credits,
            "is_on" => form.is_on,
            // One that is there already keeps when it was made.
            "now" => now,
        },
    )?;
    Ok(())
}

fn save_task(work: &mut Work<'_>, track: &str, task: &Task) -> Result<bool, StoreError> {
    let before: Option<(String, String)> = work.exec_first(
        "SELECT action_type, parameter FROM reward_track_tasks WHERE track_id = ? AND id = ? \
         FOR UPDATE",
        (track, &task.id),
    )?;
    let is_another = before.is_none_or(|(action, detail)| {
        !action.eq_ignore_ascii_case(&task.action) || detail != task.detail
    });
    if is_another {
        work.exec_drop(
            "DELETE FROM users_reward_track_tasks WHERE track_id = ? AND task_id = ?",
            (track, &task.id),
        )?;
    }
    work.exec_drop(
        "INSERT INTO reward_track_tasks (track_id, id, action_type, parameter, premium, sort_order) \
         VALUES (?, ?, ?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE action_type = VALUES(action_type), parameter = VALUES(parameter), \
             premium = VALUES(premium), sort_order = VALUES(sort_order)",
        (
            track,
            &task.id,
            &task.action,
            &task.detail,
            task.is_premium,
            task.order,
        ),
    )?;
    work.exec_drop(
        "DELETE FROM reward_track_task_levels WHERE track_id = ? AND task_id = ?",
        (track, &task.id),
    )?;
    for (number, level) in (1_i32..).zip(&task.levels) {
        work.exec_drop(
            "INSERT INTO reward_track_task_levels \
                 (track_id, task_id, level, required_count, points_reward, premium) \
             VALUES (?, ?, ?, ?, ?, ?)",
            (
                track,
                &task.id,
                number,
                level.needed,
                level.points,
                level.is_premium,
            ),
        )?;
    }
    Ok(is_another)
}

fn save_prize(work: &mut Work<'_>, track: &str, prize: &Prize) -> Result<(), StoreError> {
    work.exec_drop(
        "INSERT INTO reward_track_prizes (track_id, id, required_points, product_item_type_id, \
             reward_type, extra_params, reward_amount, premium, sort_order) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE required_points = VALUES(required_points), \
             product_item_type_id = VALUES(product_item_type_id), \
             reward_type = VALUES(reward_type), extra_params = VALUES(extra_params), \
             reward_amount = VALUES(reward_amount), premium = VALUES(premium), \
             sort_order = VALUES(sort_order)",
        (
            track,
            &prize.id,
            prize.needed,
            prize.picture,
            prize.reward.kind.trim().to_lowercase(),
            &prize.reward.extra,
            prize.reward.amount,
            prize.is_premium,
            prize.order,
        ),
    )?;
    Ok(())
}

/// Takes something away, with everything on it and how far anybody was with it.
fn delete(work: &mut Work<'_>, what: &str, track: &str, id: &str) -> Result<(), StoreError> {
    match what {
        "track" => {
            for question in [
                "DELETE FROM users_reward_track_prizes WHERE track_id = ?",
                "DELETE FROM users_reward_track_tasks WHERE track_id = ?",
                "DELETE FROM users_reward_tracks WHERE track_id = ?",
                "DELETE FROM reward_track_texts WHERE track_id = ?",
                "DELETE FROM reward_track_prizes WHERE track_id = ?",
                "DELETE FROM reward_track_task_levels WHERE track_id = ?",
                "DELETE FROM reward_track_tasks WHERE track_id = ?",
                "DELETE FROM reward_tracks WHERE id = ?",
            ] {
                work.exec_drop(question, (track,))?;
            }
        }
        "task" => {
            for question in [
                "DELETE FROM users_reward_track_tasks WHERE track_id = ? AND task_id = ?",
                "DELETE FROM reward_track_task_levels WHERE track_id = ? AND task_id = ?",
                "DELETE FROM reward_track_tasks WHERE track_id = ? AND id = ?",
            ] {
                work.exec_drop(question, (track, id))?;
            }
        }
        _ => {
            for question in [
                "DELETE FROM users_reward_track_prizes WHERE track_id = ? AND prize_id = ?",
                "DELETE FROM reward_track_prizes WHERE track_id = ? AND id = ?",
            ] {
                work.exec_drop(question, (track, id))?;
            }
        }
    }
    Ok(())
}
