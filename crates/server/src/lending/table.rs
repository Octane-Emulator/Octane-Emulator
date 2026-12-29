//! What people have on loan, in the database.

use mysql::prelude::Queryable;
use mysql::{Row, TxOpts};
use polaris_persistence::Prepared;

use super::records::LoanRecords;
use super::{Allotment, Builder, Front, Loan, Looked, Turn};
use crate::club::{Club, table as club};
use crate::furniture::{StoredItem, table as furniture};
use crate::room::Access;
use crate::shop::till::id_of;
use crate::store::{Columns, MySqlStore, StoreError};

/// How much somebody may have more than others.
fn allotment<C: Queryable>(conn: &mut Prepared<C>, user: i32) -> Result<Allotment, StoreError> {
    let known: Option<(i32, i32)> = conn.exec_first(
        "SELECT builders_club_furni_limit, builders_club_bonus_furni FROM users_settings WHERE user_id = ?",
        (user,),
    )?;
    Ok(
        known.map_or_else(Allotment::default, |(longest, bonus)| Allotment {
            longest,
            bonus,
        }),
    )
}

/// Has somebody have more from now on, as a part of something else.
pub(crate) fn allow<C: Queryable>(
    conn: &mut Prepared<C>,
    user: i32,
    more: Allotment,
) -> Result<(), StoreError> {
    if more == Allotment::default() {
        return Ok(());
    }
    Ok(conn.exec_drop(
        "UPDATE users_settings SET builders_club_furni_limit = GREATEST(builders_club_furni_limit, ?), \
             builders_club_bonus_furni = builders_club_bonus_furni + ? \
         WHERE user_id = ?",
        (more.longest, more.bonus, user),
    )?)
}

/// Looks whether a room is to be hidden, and writes down what becomes of it.
fn look_over<C: Queryable>(
    conn: &mut Prepared<C>,
    row: Row,
    is_member: bool,
) -> Result<Looked, StoreError> {
    let mut row = Columns(row);
    let (access, before): (String, String) =
        (row.get("state")?, row.get("builders_club_original_state")?);
    let was = Front {
        access: Access::from_name(&access).unwrap_or(Access::Open),
        before: Access::from_name(&before).unwrap_or(Access::Open),
        is_hidden: row.flag("builders_club_trial_locked")?,
    };
    let has_loans: bool = row.get("has_loans")?;
    let (front, turn) = was.turned(has_loans, is_member);
    let room = row.get("id")?;
    if front != was || turn != Turn::None {
        conn.exec_drop(
            "UPDATE rooms SET state = ?, builders_club_original_state = ?, builders_club_trial_locked = ? \
             WHERE id = ?",
            (front.access.name(), front.before.name(), front.is_hidden, room),
        )?;
    }
    Ok(Looked {
        room,
        owner: row.get("owner_id")?,
        front,
        turn,
    })
}

/// The rooms this is true of, as [`look_over`] takes them.
fn rooms_where(which: &str) -> String {
    format!(
        "SELECT r.id, r.owner_id, r.state, r.builders_club_original_state, r.builders_club_trial_locked, \
             EXISTS (SELECT 1 FROM builders_club_items b WHERE b.room_id = r.id) AS has_loans \
         FROM rooms r WHERE {which} ORDER BY r.id"
    )
}

impl LoanRecords for MySqlStore {
    fn builder(&self, user: i32, now: i64) -> Result<Builder, StoreError> {
        let mut conn = self.conn()?;
        let placed: Option<i32> = conn.exec_first(
            "SELECT COUNT(*) FROM builders_club_items WHERE user_id = ? AND room_id > 0",
            (user,),
        )?;
        Ok(Builder {
            placed: placed.unwrap_or(0),
            is_member: club::membership(&mut conn, user, Club::Builders)?.runs(now),
            allotment: allotment(&mut conn, user)?,
        })
    }

    fn head_of_guild(&self, guild: i32) -> Result<Option<i32>, StoreError> {
        let head = self
            .conn()?
            .exec_first("SELECT user_id FROM guilds WHERE id = ?", (guild,))?;
        Ok(head)
    }

    fn lend(&self, loan: &Loan) -> Result<Option<StoredItem>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        // Whoever has one of these speaks for whoever owns it.
        let is_kept: Option<i32> = work.exec_first(
            "SELECT id FROM items_base WHERE id = ? \
             AND (interaction_type = 'wf_xtra_var_web_api' OR item_name = 'wf_xtra_var_web_api')",
            (loan.article,),
        )?;
        if is_kept.is_some() {
            return Ok(None);
        }
        let id = id_of(&work.exec_iter(
            "INSERT INTO items (user_id, item_id, extra_data, limited_data) VALUES (?, ?, ?, '0:0')",
            (loan.borrower, loan.article, &loan.state),
        )?);
        work.exec_drop(
            "INSERT INTO builders_club_items (item_id, user_id, room_id) VALUES (?, ?, ?)",
            (id, loan.borrower, loan.room),
        )?;
        let item = furniture::one(&mut work, id)?;
        work.commit()?;
        Ok(item)
    }

    fn end_loan(&self, item: i32) -> Result<Option<i32>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let borrower: Option<i32> = work.exec_first(
            "SELECT user_id FROM builders_club_items WHERE item_id = ?",
            (item,),
        )?;
        if borrower.is_some() {
            work.exec_drop("DELETE FROM builders_club_items WHERE item_id = ?", (item,))?;
            work.exec_drop("DELETE FROM items WHERE id = ?", (item,))?;
        }
        work.commit()?;
        Ok(borrower)
    }

    fn end_loose_loans(&self, room: i32) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        work.exec_drop(
            "DELETE i FROM items i JOIN builders_club_items b ON b.item_id = i.id \
             WHERE b.room_id = ? AND i.room_id = 0",
            (room,),
        )?;
        work.exec_drop(
            "DELETE b FROM builders_club_items b LEFT JOIN items i ON i.id = b.item_id \
             WHERE b.room_id = ? AND i.id IS NULL",
            (room,),
        )?;
        Ok(work.commit()?)
    }

    fn look_over(&self, room: i32, now: i64) -> Result<Option<Looked>, StoreError> {
        let mut conn = self.conn()?;
        let row: Option<Row> = conn.exec_first(rooms_where("r.id = ?"), (room,))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let owner = row.get("owner_id").unwrap_or(0);
        let is_member = club::membership(&mut conn, owner, Club::Builders)?.runs(now);
        look_over(&mut conn, row, is_member).map(Some)
    }

    fn look_over_rooms_of(&self, owner: i32, now: i64) -> Result<Vec<Looked>, StoreError> {
        let mut conn = self.conn()?;
        let rows: Vec<Row> = conn.exec(rooms_where("r.owner_id = ?"), (owner,))?;
        let is_member = club::membership(&mut conn, owner, Club::Builders)?.runs(now);
        rows.into_iter()
            .map(|row| look_over(&mut conn, row, is_member))
            .collect()
    }

    fn has_loans_in_rooms_of(&self, owner: i32) -> Result<bool, StoreError> {
        let one: Option<i32> = self.conn()?.exec_first(
            "SELECT 1 FROM builders_club_items b JOIN rooms r ON r.id = b.room_id \
             WHERE r.owner_id = ? LIMIT 1",
            (owner,),
        )?;
        Ok(one.is_some())
    }

    fn leave_builders(&self, user: i32, now: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users_subscriptions SET active = 0 \
             WHERE user_id = ? AND subscription_type = ? AND active = 1 \
                 AND timestamp_start + duration <= ?",
            (user, Club::Builders.name(), now),
        )?)
    }
}
