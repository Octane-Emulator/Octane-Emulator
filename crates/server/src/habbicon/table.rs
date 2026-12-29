//! Habbicons in the tables `habbicons`, `habbicon_collections` and `users_habbicons`.

use mysql::prelude::Queryable;
use mysql::{Row, Transaction, TxOpts};
use polaris_persistence::Prepared;

use super::records::HabbiconRecords;
use super::{
    Album, Change, Deed, MOST_RECENT, Plan, Price, Refusal, State, StoredCollection, StoredHabbicon,
};
use crate::purse::table::{book_within, hold};
use crate::purse::{Currency, Verdict};
use crate::store::{Columns, MySqlStore, StoreError};

type Work<'a> = Prepared<Transaction<'a>>;

impl HabbiconRecords for MySqlStore {
    fn habbicons(&self, user: i32) -> Result<Album, StoreError> {
        album(&mut self.conn()?, user)
    }

    fn change_habbicons(
        &self,
        user: i32,
        deed: Deed,
    ) -> Result<Result<Change, Refusal>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let changed = change_within(&mut work, user, |album| album.plan(deed))?;
        finish(work, changed)
    }

    fn give_habbicon(
        &self,
        user: i32,
        habbicon: i32,
    ) -> Result<Result<Change, Refusal>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let changed = give_within(&mut work, user, habbicon)?;
        finish(work, changed)
    }

    fn use_habbicon(
        &self,
        user: i32,
        habbicon: i32,
        now: i64,
    ) -> Result<Option<Album>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        if !hold(&mut work, user)? {
            return Ok(None);
        }
        let before = album(&mut work, user)?;
        let state = before.get(habbicon).map(|one| one.state);
        let Some(state) = state.filter(|state| state.is_owned()) else {
            return Ok(None);
        };
        keep(&mut work, user, (habbicon, state, false))?;
        // However fast they come, each is later than the one before.
        let last: Option<i64> = work.exec_first(
            "SELECT COALESCE(MAX(last_used), 0) FROM users_habbicons WHERE user_id = ?",
            (user,),
        )?;
        let at = last.unwrap_or_default().saturating_add(1).max(now);
        work.exec_drop(
            "UPDATE users_habbicons SET last_used = ? WHERE user_id = ? AND habbicon_id = ?",
            (at, user, habbicon),
        )?;
        let after = album(&mut work, user)?;
        work.commit()?;
        Ok(Some(after))
    }

    fn see_habbicons(&self, user: i32, which: Option<&[i32]>) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let Some(which) = which else {
            return Ok(conn.exec_drop(
                "UPDATE users_habbicons SET unseen = 0 WHERE user_id = ?",
                (user,),
            )?);
        };
        if which.is_empty() {
            return Ok(());
        }
        let marks = vec!["?"; which.len()].join(", ");
        let numbers: Vec<i32> = std::iter::once(user).chain(which.iter().copied()).collect();
        Ok(conn.exec_drop(
            format!(
                "UPDATE users_habbicons SET unseen = 0 WHERE user_id = ? AND habbicon_id IN ({marks})"
            ),
            numbers,
        )?)
    }
}

/// Keeps what was done, unless nothing came of it.
fn finish<T>(work: Work<'_>, done: Result<T, Refusal>) -> Result<Result<T, Refusal>, StoreError> {
    if done.is_ok() {
        work.commit()?;
    } else {
        work.rollback()?;
    }
    Ok(done)
}

/// Does what somebody's album says is to be done, along with whatever else is. Whoever calls this undoes it all when it is
/// refused.
fn change_within(
    work: &mut Work<'_>,
    user: i32,
    plan: impl FnOnce(&Album) -> Result<Plan, Refusal>,
) -> Result<Result<Change, Refusal>, StoreError> {
    if !hold(work, user)? {
        return Ok(Err(Refusal::Impossible));
    }
    let before = album(work, user)?;
    let Plan { price, kept } = match plan(&before) {
        Ok(plan) => plan,
        Err(why) => return Ok(Err(why)),
    };
    let mut paid = Vec::new();
    if !price.is_nothing() {
        let unique: Option<String> = work.exec_first("SELECT UUID()", ())?;
        let name = format!("habbicon:{user}:{}", unique.unwrap_or_default());
        let bookings = price.bookings(user, &name);
        let lines = match book_within(work, &bookings)? {
            Verdict::Done(lines) => lines,
            Verdict::Refused(which) => {
                let currency = bookings.get(which).map(|booking| booking.currency);
                return Ok(Err(if currency == Some(Currency::CREDITS) {
                    Refusal::TooFewCredits
                } else {
                    Refusal::TooFewPoints
                }));
            }
        };
        let booked = bookings.iter().zip(lines);
        paid.extend(booked.map(|(booking, line)| (booking.currency, booking.amount, line)));
    }
    for one in kept {
        keep(work, user, one)?;
    }
    let mut after = album(work, user)?;
    let changed = after.changed_since(&before);
    let is_reward = |&&(id, state): &&(i32, State)| {
        let then = before.get(id).map(|one| one.state);
        state == State::Claimable && then == Some(State::Reward)
    };
    // What there is for a whole collection is new as soon as they can claim it.
    let rewards: Vec<i32> = changed
        .iter()
        .filter(is_reward)
        .map(|(id, _)| *id)
        .collect();
    for &reward in &rewards {
        keep(work, user, (reward, State::Claimable, true))?;
    }
    if !rewards.is_empty() {
        after = album(work, user)?;
    }
    Ok(Ok(Change {
        album: after,
        changed,
        paid,
    }))
}

/// Gives somebody a habbicon for nothing, along with whatever else is done. Whoever has it, or could just claim it, does not
/// get it.
pub(crate) fn give_within(
    work: &mut Work<'_>,
    user: i32,
    habbicon: i32,
) -> Result<Result<Change, Refusal>, StoreError> {
    change_within(work, user, |album| match album.get(habbicon) {
        None => Err(Refusal::Impossible),
        Some(one) if one.state.is_collected() => Err(Refusal::Already),
        Some(_) => Ok(Plan {
            price: Price::default(),
            kept: vec![(habbicon, State::Owned, true)],
        }),
    })
}

/// Why nobody can sell somebody a habbicon, if they cannot.
pub(crate) fn unsaleable(
    work: &mut Work<'_>,
    user: i32,
    habbicon: i32,
) -> Result<Option<Refusal>, StoreError> {
    let state = album(work, user)?.get(habbicon).map(|one| one.state);
    Ok(match state {
        Some(State::NotOwned) => None,
        Some(state) if state.is_collected() => Some(Refusal::Already),
        _ => Some(Refusal::Impossible),
    })
}

/// Writes down how somebody stands with a habbicon. What is new stays so until they look.
fn keep(
    work: &mut Work<'_>,
    user: i32,
    (habbicon, state, is_new): (i32, State, bool),
) -> Result<(), StoreError> {
    Ok(work.exec_drop(
        "INSERT INTO users_habbicons (user_id, habbicon_id, state, unseen) VALUES (?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE state = VALUES(state), unseen = unseen OR VALUES(unseen)",
        (user, habbicon, state.get(), is_new),
    )?)
}

/// How somebody stands with every habbicon there is.
pub(crate) fn album<Q: Queryable>(conn: &mut Prepared<Q>, user: i32) -> Result<Album, StoreError> {
    let habbicons: Vec<Row> = conn.exec(
        "SELECT h.id, h.collection_id, h.name, h.cost_credits, h.cost_points, h.points_type, \
             h.available, h.default_owned, u.state, u.unseen \
         FROM habbicons h JOIN habbicon_collections c ON c.id = h.collection_id \
         LEFT JOIN users_habbicons u ON u.habbicon_id = h.id AND u.user_id = ? \
         ORDER BY h.collection_id, h.id",
        (user,),
    )?;
    let collections: Vec<Row> = conn.exec(
        "SELECT id, name, reward_id, cost_credits, cost_points, points_type \
         FROM habbicon_collections ORDER BY id",
        (),
    )?;
    let recent: Vec<i32> = conn.exec(
        "SELECT habbicon_id FROM users_habbicons \
         WHERE user_id = ? AND last_used > 0 AND state IN (2, 3) \
         ORDER BY last_used DESC, habbicon_id DESC LIMIT ?",
        (user, MOST_RECENT),
    )?;
    let habbicons = habbicons.into_iter().map(|row| habbicon(&mut Columns(row)));
    let collections = collections
        .into_iter()
        .map(|row| collection(&mut Columns(row)));
    Ok(Album::new(
        habbicons.collect::<Result<_, _>>()?,
        collections.collect::<Result<_, _>>()?,
        recent,
    ))
}

fn habbicon(row: &mut Columns) -> Result<StoredHabbicon, StoreError> {
    let state: Option<i32> = row.get("state")?;
    let is_unseen = row.get_or("unseen", false)?;
    Ok(StoredHabbicon {
        id: row.get("id")?,
        collection: row.get("collection_id")?,
        name: row.get("name")?,
        price: price(row)?,
        is_available: row.flag("available")?,
        is_everybodys: row.flag("default_owned")?,
        had: state.and_then(State::kept).map(|state| (state, is_unseen)),
    })
}

fn collection(row: &mut Columns) -> Result<StoredCollection, StoreError> {
    Ok(StoredCollection {
        id: row.get("id")?,
        name: row.get("name")?,
        reward: row.get("reward_id")?,
        price: price(row)?,
    })
}

fn price(row: &mut Columns) -> Result<Price, StoreError> {
    Ok(Price {
        credits: row.get("cost_credits")?,
        points: row.get("cost_points")?,
        currency: row.get("points_type")?,
    })
}
