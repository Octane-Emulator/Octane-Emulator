//! The tasks of the day in the database.

use mysql::Row;
use octane_game::{Goal, OpenTo};
use octane_persistence::{PooledConn, Prepared};

use super::{Effort, Efforts, OnDay, Status, Task};
use crate::pet::Fauna;
use crate::prize::table::hand_out;
use crate::prize::{Present, Reward};
use crate::shop::Receipt;
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// Writes down how far somebody is with a task. Whoever has taken the reward for one has.
const KEEP: &str = "INSERT INTO users_daily_tasks (user_id, task_id, task_day, repeats, status, updated_at) \
     VALUES (?, ?, DATE_ADD('1970-01-01', INTERVAL ? DAY), ?, ?, ?) \
     ON DUPLICATE KEY UPDATE repeats = VALUES(repeats), status = GREATEST(status, VALUES(status)), \
         updated_at = VALUES(updated_at)";

/// All there are, without those for something nobody knows.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<Task>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        "SELECT id, code, goal_type, goal_data, required_repeats, is_bonus, reward_type, reward_extra, \
             reward_amount, catalog_name, image_version, sort_order \
         FROM daily_tasks WHERE enabled = 1 ORDER BY is_bonus, sort_order, id",
        (),
    )?;
    let tasks = rows.into_iter().map(|row| read(&mut Columns(row)));
    tasks.filter_map(Result::transpose).collect()
}

fn read(row: &mut Columns) -> Result<Option<Task>, StoreError> {
    let id = row.get("id")?;
    let goal: String = row.get("goal_type")?;
    let Some(goal) = Goal::named(&goal) else {
        tracing::warn!(
            task = id,
            goal,
            "nobody can do this task of the day: its goal is not known"
        );
        return Ok(None);
    };
    let open_to = match goal {
        Goal::Wired => OpenTo::named(&row.get_or("goal_data", String::new())?),
        _ => OpenTo::None,
    };
    Ok(Some(Task {
        id,
        code: row.get("code")?,
        goal,
        needed: row.get::<i32>("required_repeats")?.max(1),
        is_bonus: row.flag("is_bonus")?,
        reward: Reward {
            kind: row.get("reward_type")?,
            extra: row.get("reward_extra")?,
            amount: row.get("reward_amount")?,
        },
        page: row.get("catalog_name")?,
        image: row.get("image_version")?,
        order: row.get("sort_order")?,
        open_to,
    }))
}

/// How far somebody is with the tasks of today, and what they can still take a reward for.
pub(crate) fn of(conn: &mut Conn, user: i32) -> Result<Efforts, StoreError> {
    let rows: Vec<(i32, i64, i32, i32)> = conn.exec(
        "SELECT task_id, DATEDIFF(task_day, '1970-01-01'), repeats, status \
         FROM users_daily_tasks \
         WHERE user_id = ? AND task_day >= DATE_SUB(UTC_DATE(), INTERVAL 7 DAY) \
           AND (task_day >= UTC_DATE() OR status = 1)",
        (user,),
    )?;
    let efforts = rows.into_iter().map(|(task, day, repeats, status)| {
        let status = Status::new(status);
        ((day, task), Effort { repeats, status })
    });
    Ok(Efforts(efforts.collect()))
}

/// Writes down how far somebody is with a task of some day.
pub(crate) fn keep(
    conn: &mut Conn,
    user: i32,
    (day, task): OnDay,
    effort: Effort,
    now: i64,
) -> Result<(), StoreError> {
    let status = effort.status.get();
    conn.exec_drop(KEEP, (user, task, day, effort.repeats, status, now))?;
    Ok(())
}

/// Writes down that somebody has taken the reward for a task, and gives it to them, or has it wait for them. `None`, and
/// nothing of it, when neither can be, or they have taken it already: whoever comes back quickly can be let in before it is
/// written down.
pub(crate) fn claim(
    conn: &mut Conn,
    present: &Present,
    ((day, task), effort): (OnDay, Effort),
    fauna: &Fauna,
    now: i64,
) -> Result<Option<Receipt>, StoreError> {
    let (user, status) = (present.user, effort.status.get());
    hand_out(conn, present, fauna, now, |work| {
        let before: Option<u8> = work.exec_first(
            "SELECT status FROM users_daily_tasks \
             WHERE user_id = ? AND task_id = ? AND task_day = DATE_ADD('1970-01-01', INTERVAL ? DAY) \
             FOR UPDATE",
            (user, task, day),
        )?;
        if before == Some(Status::Claimed.get()) {
            return Ok(false);
        }
        work.exec_drop(KEEP, (user, task, day, effort.repeats, status, now))?;
        Ok(true)
    })
}
