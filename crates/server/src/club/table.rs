//! Who is in a club, and what that costs, in the database.

use mysql::{PooledConn, TxOpts};
use polaris_persistence::Prepared;

use super::{Club, Joined, Joining, Limits, Membership, Plan, Sort, Spell};
use crate::shop::till::{Price, take};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// What the clubs offer. What cannot be read is reported, and is not in it.
pub(crate) fn plans(conn: &mut Conn) -> Result<Vec<Plan>, StoreError> {
    let rows = conn.exec(
        "SELECT id, name, days, credits, points, points_type, type, deal, giftable \
         FROM catalog_club_offers WHERE enabled = '1' ORDER BY id",
        (),
    )?;
    let plans = rows.into_iter().map(|row| plan(&mut Columns(row)));
    Ok(plans
        .filter_map(|plan| {
            plan.inspect_err(|error| tracing::error!(%error, "an offer of the club is left out"))
                .ok()
        })
        .collect())
}

fn plan(row: &mut Columns) -> Result<Plan, StoreError> {
    let sort: String = row.get("type")?;
    Ok(Plan {
        id: row.get("id")?,
        name: row.get("name")?,
        days: row.get("days")?,
        credits: row.get("credits")?,
        points: row.get("points")?,
        currency: row.get("points_type")?,
        sort: Sort::of(&sort),
        is_a_deal: row.flag("deal")?,
        is_giftable: row.flag("giftable")?,
    })
}

/// How somebody stands with a club.
pub(crate) fn membership(conn: &mut Conn, user: i32, club: Club) -> Result<Membership, StoreError> {
    let spells: Vec<(i64, i64, bool)> = conn.exec(
        "SELECT timestamp_start, duration, active FROM users_subscriptions \
         WHERE user_id = ? AND subscription_type = ? \
             AND timestamp_start IS NOT NULL AND duration IS NOT NULL AND active IS NOT NULL",
        (user, club.name()),
    )?;
    let spells: Vec<Spell> = spells
        .into_iter()
        .map(|(since, lasts, is_open)| Spell {
            since,
            lasts,
            is_open,
        })
        .collect();
    Ok(Membership::of(&spells))
}

/// Has somebody pay and be in a club for that long, or neither.
pub(crate) fn join(conn: &mut Conn, joining: &Joining) -> Result<Joined, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let Joining {
        user, club, bill, ..
    } = *joining;
    let price = Price {
        credits: if joining.is_spared.0 { 0 } else { bill.credits },
        points: if joining.is_spared.1 { 0 } else { bill.points },
        currency: bill.currency,
    };
    let name = format!("catalog-payment:{user}");
    let Some(paid) = take(&mut work, user, price, &name, true)? else {
        work.rollback()?;
        return Ok(Joined::TooPoor);
    };
    let current: Option<(u64, i64, i64)> = work.exec_first(
        "SELECT id, timestamp_start, duration FROM users_subscriptions \
         WHERE user_id = ? AND subscription_type = ? AND active = 1 \
             AND timestamp_start + duration > ? \
         ORDER BY timestamp_start + duration DESC, id DESC LIMIT 1 FOR UPDATE",
        (user, club.name(), joining.now),
    )?;
    let seconds = i64::from(bill.seconds);
    // When it ends has to be a number that the client can take.
    let within = |since: i64, lasts: i64| lasts.min(i64::from(i32::MAX).saturating_sub(since));
    if let Some((id, since, lasts)) = current {
        work.exec_drop(
            "UPDATE users_subscriptions SET duration = ? WHERE id = ?",
            (within(since, lasts.saturating_add(seconds)), id),
        )?;
    } else {
        work.exec_drop(
            "INSERT INTO users_subscriptions \
                 (user_id, subscription_type, timestamp_start, duration, active) \
             VALUES (?, ?, ?, ?, 1)",
            (user, club.name(), joining.now, within(joining.now, seconds)),
        )?;
        if club == Club::Habbo {
            let Limits { friends, rooms } = joining.limits;
            work.exec_drop(
                "UPDATE users_settings SET max_friends = ?, max_rooms = ? WHERE user_id = ?",
                (friends, rooms, user),
            )?;
        }
    }
    work.commit()?;
    Ok(Joined::Done {
        membership: membership(conn, user, club)?,
        is_new: current.is_none(),
        paid,
    })
}

/// Writes down that somebody's time in the club is over.
pub(crate) fn leave(
    conn: &mut Conn,
    user: i32,
    limits: Limits,
    now: i64,
) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let left = work.exec_iter(
        "UPDATE users_subscriptions SET active = 0 \
         WHERE user_id = ? AND subscription_type = ? AND active = 1 \
             AND timestamp_start + duration <= ?",
        (user, Club::Habbo.name(), now),
    )?;
    if left.affected_rows() > 0 {
        drop(left);
        work.exec_drop(
            "UPDATE users_settings SET max_friends = ?, max_rooms = ? WHERE user_id = ?",
            (limits.friends, limits.rooms, user),
        )?;
    } else {
        drop(left);
    }
    Ok(work.commit()?)
}
