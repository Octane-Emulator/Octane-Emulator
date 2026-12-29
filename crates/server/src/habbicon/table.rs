//! Habbicons, in the database.

use mysql::prelude::Queryable;
use mysql::{Transaction, TxOpts};
use polaris_persistence::Prepared;

use super::records::HabbiconRecords;
use super::{Album, Change, Collection, Deed, Found, Icon, Plan, Price, Refusal, Standing};
use crate::purse::table::{book_within, hold};
use crate::purse::{Currency, Verdict};
use crate::store::{Columns, MySqlStore, StoreError};

type Work<'a> = Prepared<Transaction<'a>>;

fn price(row: &mut Columns) -> Result<Price, StoreError> {
    Ok(Price {
        credits: row.get("cost_credits")?,
        points: row.get("cost_points")?,
        currency: row.get("points_type")?,
    })
}

fn found(row: &mut Columns) -> Result<Found, StoreError> {
    let kept: Option<i32> = row.get("state")?;
    Ok(Found {
        icon: Icon {
            id: row.get("id")?,
            name: row.get("name")?,
            collection: row.get("collection_id")?,
            standing: Standing::Missing,
            price: price(row)?,
        },
        kept: kept.map(Standing::kept),
        is_everybodys: row.get::<i32>("default_owned")? != 0,
        is_available: row.get::<i32>("available")? != 0,
        is_unseen: row.get::<Option<i32>>("unseen")?.unwrap_or_default() != 0,
    })
}

fn collection(row: &mut Columns) -> Result<Collection, StoreError> {
    Ok(Collection {
        id: row.get("id")?,
        name: row.get("name")?,
        reward: row.get("reward_id")?,
        price: price(row)?,
        is_complete: false,
        reward_standing: Standing::Unavailable,
        icons: Vec::new(),
    })
}

/// All of them, as somebody sees them.
pub(crate) fn album<C: Queryable>(conn: &mut Prepared<C>, user: i32) -> Result<Album, StoreError> {
    let icons: Vec<mysql::Row> = conn.exec(
        "SELECT h.id, h.name, h.collection_id, h.default_owned, h.available, h.cost_credits, h.cost_points, \
             h.points_type, u.state, u.unseen \
         FROM habbicons h JOIN habbicon_collections c ON c.id = h.collection_id \
         LEFT JOIN users_habbicons u ON u.habbicon_id = h.id AND u.user_id = ? \
         ORDER BY h.collection_id, h.id",
        (user,),
    )?;
    let icons = icons.into_iter().map(|row| found(&mut Columns(row)));
    let icons = icons.collect::<Result<Vec<_>, _>>()?;
    let collections: Vec<mysql::Row> = conn.exec(
        "SELECT id, name, reward_id, cost_credits, cost_points, points_type FROM habbicon_collections ORDER BY id",
        (),
    )?;
    let collections = collections
        .into_iter()
        .map(|row| collection(&mut Columns(row)));
    let collections = collections.collect::<Result<Vec<_>, _>>()?;
    let recent = conn.exec(
        "SELECT habbicon_id FROM users_habbicons WHERE user_id = ? AND last_used > 0 AND state IN (2, 3) \
         ORDER BY last_used DESC, habbicon_id DESC LIMIT 10",
        (user,),
    )?;
    Ok(Album::assemble(icons, collections, recent))
}

fn keep(
    work: &mut Work<'_>,
    user: i32,
    id: i32,
    standing: Standing,
    is_new: bool,
) -> Result<(), StoreError> {
    Ok(work.exec_drop(
        "INSERT INTO users_habbicons (user_id, habbicon_id, state, unseen) VALUES (?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE state = VALUES(state), unseen = unseen OR VALUES(unseen)",
        (user, id, standing as i32, is_new),
    )?)
}

/// Does what is planned. Whoever calls this undoes it when it is refused.
fn carry_out(
    work: &mut Work<'_>,
    user: i32,
    before: &Album,
    plan: &Plan,
) -> Result<Result<Change, Refusal>, StoreError> {
    let mut change = Change::default();
    let bookings = if plan.price.is_nothing() {
        Vec::new()
    } else {
        let unique: Option<String> = work.exec_first("SELECT UUID()", ())?;
        let name = format!("habbicon:{user}:{}", unique.unwrap_or_default());
        plan.price.bookings(user, &name)
    };
    match book_within(work, &bookings)? {
        Verdict::Done(lines) => {
            let paid = bookings.iter().zip(lines);
            let paid = paid.map(|(booking, line)| (booking.currency, booking.amount, line));
            change.paid = paid.collect();
        }
        Verdict::Refused(at) => {
            let currency = bookings.get(at).map(|booking| booking.currency);
            return Ok(Err(if currency == Some(Currency::CREDITS) {
                Refusal::TooFewCredits
            } else {
                Refusal::TooFewPoints
            }));
        }
    }
    for &id in &plan.icons {
        keep(work, user, id, plan.standing, plan.are_new)?;
    }
    let after = album(work, user)?;
    change.changed = after.since(before);
    let earned = after.newly_earned(before);
    for &id in &earned {
        keep(work, user, id, Standing::Claimable, true)?;
    }
    change.album = if earned.is_empty() {
        after
    } else {
        album(work, user)?
    };
    Ok(Ok(change))
}

/// Gives somebody one, with whatever else is done together. If it is refused nothing has been done.
pub(crate) fn give_within(
    work: &mut Work<'_>,
    user: i32,
    id: i32,
    is_sold: bool,
) -> Result<Result<Change, Refusal>, StoreError> {
    if !hold(work, user)? {
        return Ok(Err(Refusal::Impossible));
    }
    let before = album(work, user)?;
    match before.gift(id, is_sold) {
        Ok(plan) => carry_out(work, user, &before, &plan),
        Err(refusal) => Ok(Err(refusal)),
    }
}

/// Why nobody can sell somebody one, if they cannot.
pub(crate) fn unsaleable(
    work: &mut Work<'_>,
    user: i32,
    id: i32,
) -> Result<Option<Refusal>, StoreError> {
    Ok(album(work, user)?.gift(id, true).err())
}

impl HabbiconRecords for MySqlStore {
    fn album(&self, user: i32) -> Result<Album, StoreError> {
        album(&mut self.conn()?, user)
    }

    fn collect_icon(
        &self,
        user: i32,
        deed: Deed,
        id: i32,
    ) -> Result<Result<Change, Refusal>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        if !hold(&mut work, user)? {
            return Ok(Err(Refusal::Impossible));
        }
        let before = album(&mut work, user)?;
        let done = match before.plan(deed, id) {
            Ok(plan) => carry_out(&mut work, user, &before, &plan)?,
            Err(refusal) => Err(refusal),
        };
        if done.is_ok() {
            work.commit()?;
        } else {
            work.rollback()?;
        }
        Ok(done)
    }

    fn give_icon(&self, user: i32, id: i32) -> Result<Result<Change, Refusal>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let given = give_within(&mut work, user, id, false)?;
        work.commit()?;
        Ok(given)
    }

    fn use_icon(&self, user: i32, id: i32, millis: i64) -> Result<Option<Album>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        if !hold(&mut work, user)? {
            return Ok(None);
        }
        let before = album(&mut work, user)?;
        let standing = before.icon(id).map(|icon| icon.standing);
        let Some(standing) = standing.filter(|standing| standing.is_owned()) else {
            return Ok(None);
        };
        keep(&mut work, user, id, standing, false)?;
        let last: Option<i64> = work.exec_first(
            "SELECT COALESCE(MAX(last_used), 0) FROM users_habbicons WHERE user_id = ?",
            (user,),
        )?;
        let at = millis.max(last.unwrap_or_default().saturating_add(1));
        work.exec_drop(
            "UPDATE users_habbicons SET last_used = ? WHERE user_id = ? AND habbicon_id = ?",
            (at, user, id),
        )?;
        let after = album(&mut work, user)?;
        work.commit()?;
        Ok(Some(after))
    }

    fn have_seen_icons(&self, user: i32, ids: &[i32]) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        if ids.is_empty() {
            return Ok(conn.exec_drop(
                "UPDATE users_habbicons SET unseen = FALSE WHERE user_id = ?",
                (user,),
            )?);
        }
        for id in ids {
            conn.exec_drop(
                "UPDATE users_habbicons SET unseen = FALSE WHERE user_id = ? AND habbicon_id = ?",
                (user, id),
            )?;
        }
        Ok(())
    }
}
