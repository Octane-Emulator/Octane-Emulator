//! Chests in the tables `wired_chests`, `wired_chest_items`, `wired_chest_transactions` and `wired_chest_notifications`.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

use mysql::prelude::Queryable;
use mysql::{Params, Transaction, TxOpts, Value, params};
use octane_game::ItemId;
use octane_game::furniture::chest::Keeps;
use octane_persistence::{PooledConn, Prepared};

use super::ledger::{
    Deed, Details, KEPT_FOR, Line, Overview, Query, Summary, method, put_together,
};
use super::records::ChestRecords;
use super::{
    Emptied, Emptying, Enlarging, Filling, Notice, Page, Part, Payment, Settlement, StoredChest,
    StoredPiece,
};
use crate::furniture::table as furniture;
use crate::purse::table::book_within;
use crate::purse::{Booking, Currency, Name, Verdict};
use crate::shop::till::id_of;
use crate::store::{Columns, MySqlStore, StoreError, if_there};

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// How many things one statement is about.
const AT_ONCE: usize = 500;

/// How many things are kept for somebody to be told.
const MOST_NOTICES: usize = 5;

/// How long the names in a table are at most.
const NAME_LENGTH: usize = 64;

/// How long what is said of a transaction is at most.
const ABOUT_LENGTH: usize = 255;

/// What a copy of furniture is made of, wherever it is.
const MAKE: &str =
    "item_id, extra_data, wired_data, limited_data, guild_id, expires, allow_underpass";

const NEW_CHEST: &str = "INSERT IGNORE INTO wired_chests \
         (item_id, kind, coins, capacity_level, settings, owner_id) \
     VALUES (:chest, :keeps, 0, :level, :settings, \
         COALESCE((SELECT i.user_id FROM items i WHERE i.id = :chest), 0))";

impl ChestRecords for MySqlStore {
    fn keep_chest(&self, page: &Page) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(NEW_CHEST, new_chest(page))?;
        Ok(conn.exec_drop(
            "UPDATE wired_chests SET settings = ?, owner_id = \
                 COALESCE((SELECT i.user_id FROM items i WHERE i.id = ? AND i.user_id > 0), owner_id) \
             WHERE item_id = ?",
            (&page.settings, page.chest.get(), page.chest.get()),
        )?)
    }

    fn fill_chest(&self, filling: &Filling) -> Result<Vec<i32>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let there = fill_within(&mut work, filling)?.unwrap_or_default();
        if there.is_empty() {
            work.rollback()?;
        } else {
            work.commit()?;
        }
        Ok(there)
    }

    fn settle_deal(&self, settlement: &Settlement) -> Result<Option<Vec<Emptied>>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let settled = settle_within(&mut work, settlement)?;
        if settled.is_some() {
            work.commit()?;
        } else {
            work.rollback()?;
        }
        Ok(settled)
    }

    fn may_all_trade(&self, users: &[i32], is_earned: bool, now: i64) -> Result<bool, StoreError> {
        if users.is_empty() {
            return Ok(true);
        }
        let kept_from_it: Option<i32> = self.conn()?.exec_first(
            format!(
                "SELECT us.user_id FROM users_settings us \
                 WHERE us.user_id IN ({}) AND ((? AND us.perk_trade <> '1') \
                     OR COALESCE((SELECT IF(MAX(s.trade_locked_until) > 0, \
                             MAX(s.trade_locked_until) > ?, NULL) \
                         FROM sanctions s WHERE s.habbo_id = us.user_id), us.can_trade <> '1')) \
                 LIMIT 1",
                marks(users)
            ),
            with([], users)
                .into_iter()
                .chain([is_earned.into(), now.into()])
                .collect::<Vec<Value>>(),
        )?;
        Ok(kept_from_it.is_none())
    }

    fn empty_chests(&self, emptying: &Emptying) -> Result<Option<Emptied>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let emptied = empty_within(&mut work, emptying)?;
        if emptied.is_some() {
            work.commit()?;
        } else {
            work.rollback()?;
        }
        Ok(emptied)
    }

    fn enlarge_chest(&self, enlarging: &Enlarging) -> Result<Verdict, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let page = &enlarging.page;
        let chest = page.chest.get();
        let before = Page {
            level: enlarging.before,
            ..page.clone()
        };
        work.exec_drop(NEW_CHEST, new_chest(&before))?;
        let grown = work
            .exec_iter(
                "UPDATE wired_chests SET capacity_level = ?, settings = ? \
                 WHERE item_id = ? AND capacity_level = ?",
                (page.level, &page.settings, chest, enlarging.before),
            )?
            .affected_rows();
        let verdict = if grown == 1 {
            book_within(&mut work, &enlarging.bookings)?
        } else {
            Verdict::Refused(enlarging.bookings.len())
        };
        match verdict {
            Verdict::Done(_) => work.commit()?,
            Verdict::Refused(_) => work.rollback()?,
        }
        Ok(verdict)
    }

    fn release_chests(
        &self,
        user: i32,
        chests: &[ItemId],
    ) -> Result<Vec<(i32, Emptied)>, StoreError> {
        let mut conn = self.conn()?;
        let mut released = Vec::new();
        for chest in chests {
            conn.exec_drop(
                "UPDATE wired_chests SET owner_id = ? WHERE item_id = ?",
                (user, chest.get()),
            )?;
            released.extend(release(&mut conn, chest.get())?);
        }
        Ok(released)
    }

    fn clear_lost_chests(&self) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        conn.exec_drop(
            "UPDATE wired_chests c JOIN items i ON i.id = c.item_id SET c.owner_id = i.user_id \
             WHERE i.user_id > 0 AND c.owner_id <> i.user_id",
            (),
        )?;
        let lost: Vec<i32> = conn.exec(
            "SELECT c.item_id FROM wired_chests c LEFT JOIN items i ON i.id = c.item_id \
             WHERE i.id IS NULL AND NOT EXISTS \
                 (SELECT 1 FROM wired_chest_items s WHERE s.id = c.item_id) \
             ORDER BY c.item_id",
            (),
        )?;
        for chest in lost {
            release(&mut conn, chest)?;
        }
        Ok(())
    }

    fn log_chests(&self, lines: &[Line]) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_batch(
            "INSERT INTO wired_chest_transactions (room_id, chest_id, chest_kind, transaction_type, \
                 source, user_id, user_name, currency_type, withdrawn, deposited, details, \
                 timestamp, transaction_key, method, definition_info) \
             VALUES (:room, :chest, :keeps, :is_out, :is_by_wired, :user, :name, -1, :taken, \
                 :given, :goods, :at, :key, :method, :about)",
            lines.iter().map(|line| {
                let deed = line.part_of.as_ref();
                params! {
                    "room" => line.room,
                    "chest" => line.chest.get(),
                    "keeps" => line.keeps.number(),
                    "is_out" => line.amount < 0,
                    "is_by_wired" => line.is_by_wired,
                    "user" => line.user,
                    "name" => shorten(&line.name, NAME_LENGTH),
                    "taken" => line.amount.min(0).saturating_neg(),
                    "given" => line.amount.max(0),
                    "goods" => Some(&line.goods).filter(|goods| !goods.is_empty()),
                    "at" => line.at,
                    "key" => deed.map_or(0, |deed| deed.key),
                    "method" => deed.map_or(-1, |deed| deed.method),
                    "about" => deed.map_or_else(String::new, |deed| shorten(&deed.about, ABOUT_LENGTH)),
                }
            }),
        )?)
    }

    fn chest_log(&self, query: &Query) -> Result<Overview, StoreError> {
        let mut conn = self.conn()?;
        if query.number == 1 {
            conn.exec_drop(
                "DELETE FROM wired_chest_transactions WHERE room_id = ? AND timestamp < ?",
                (query.room, query.now.saturating_sub(KEPT_FOR)),
            )?;
        }
        let firsts = firsts(&mut conn, query)?;
        let total = i32::try_from(firsts.len()).unwrap_or(i32::MAX);
        let pages = total.saturating_add(query.size).saturating_sub(1);
        let number = query.number.min(pages.div_euclid(query.size.max(1)).max(1));
        let skipped = number.saturating_sub(1).saturating_mul(query.size);
        let place = |number: i32| usize::try_from(number).unwrap_or(0);
        let shown = firsts.iter().skip(place(skipped)).take(place(query.size));
        let shown: Vec<First> = shown.copied().collect();
        Ok(Overview {
            total,
            number,
            size: query.size,
            deeds: summaries(&mut conn, query, &shown)?,
        })
    }

    fn chest_details(&self, room: i32, id: i32) -> Result<Option<Details>, StoreError> {
        let mut conn = self.conn()?;
        let key: Option<i64> = conn.exec_first(
            "SELECT transaction_key FROM wired_chest_transactions WHERE id = ? AND room_id = ?",
            (id, room),
        )?;
        let Some(key) = key else {
            return Ok(None);
        };
        let (which, number) = if key == 0 {
            ("id", id.into())
        } else {
            ("transaction_key", key)
        };
        let rows: Vec<mysql::Row> = conn.exec(
            format!(
                "SELECT id, chest_id, chest_kind, transaction_type, source, user_id, user_name, \
                     withdrawn, deposited, details, timestamp, transaction_key, method, \
                     definition_info \
                 FROM wired_chest_transactions WHERE room_id = ? AND {which} = ? ORDER BY id"
            ),
            (room, number),
        )?;
        let lines: Result<Vec<(i32, Line)>, StoreError> = rows
            .into_iter()
            .map(|row| line(room, &mut Columns(row)))
            .collect();
        Ok(put_together(&lines?))
    }

    fn leave_notice(&self, owner: i32, notice: &Notice, now: i64) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let kept = work.exec_drop(
            "INSERT INTO wired_chest_notifications \
                 (owner_id, chest_id, room_id, reason, chest_name, actor_name, amount, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            (
                owner,
                notice.chest.get(),
                notice.room,
                notice.reason,
                shorten(&notice.name, NAME_LENGTH),
                shorten(&notice.by, NAME_LENGTH),
                notice.amount,
                now,
            ),
        );
        if if_there(kept)?.is_none() {
            return Ok(());
        }
        let too_old: Option<i32> = work.exec_first(
            "SELECT id FROM wired_chest_notifications WHERE owner_id = ? \
             ORDER BY id DESC LIMIT 1 OFFSET ?",
            (owner, MOST_NOTICES),
        )?;
        if let Some(too_old) = too_old {
            work.exec_drop(
                "DELETE FROM wired_chest_notifications WHERE owner_id = ? AND id <= ?",
                (owner, too_old),
            )?;
        }
        Ok(work.commit()?)
    }

    fn take_notices(&self, owner: i32) -> Result<Vec<Notice>, StoreError> {
        let mut conn = self.conn()?;
        let mut work = conn.transaction(TxOpts::default())?;
        let rows = work.exec::<mysql::Row, _, _>(
            "SELECT n.chest_id, n.reason, n.chest_name, n.actor_name, n.amount, \
                 COALESCE((SELECT r.id FROM rooms r WHERE r.id = n.room_id), 0) AS room \
             FROM wired_chest_notifications n WHERE n.owner_id = ? ORDER BY n.id FOR UPDATE",
            (owner,),
        );
        let rows = if_there(rows)?.unwrap_or_default();
        if rows.is_empty() {
            work.rollback()?;
            return Ok(Vec::new());
        }
        work.exec_drop(
            "DELETE FROM wired_chest_notifications WHERE owner_id = ?",
            (owner,),
        )?;
        work.commit()?;
        rows.into_iter()
            .map(|row| {
                let mut row = Columns(row);
                Ok(Notice {
                    chest: ItemId::new(row.get("chest_id")?),
                    reason: row.get("reason")?,
                    name: row.get("chest_name")?,
                    by: row.get("actor_name")?,
                    amount: row.get("amount")?,
                    room: row.get("room")?,
                })
            })
            .collect()
    }
}

/// The first line of something that was done with chests: its number, and what all lines of that have in common, or zero if it is
/// the only one.
type First = (i32, i64);

/// The first line of each thing that a page can be of, the last thing first.
///
/// A busy room has hundreds of thousands of lines. Having the database put all of them together, to show a hundred, takes it more
/// than a second, and telling the numbers of all of them a tenth of that.
fn firsts(conn: &mut Conn, query: &Query) -> Result<Vec<First>, StoreError> {
    let keeps = query.about.map(Keeps::number);
    let is_of_one_chest = query.chest.get() > 0;
    let mut firsts: Vec<First> = if is_of_one_chest {
        conn.exec(
            "SELECT id, transaction_key FROM wired_chest_transactions \
             WHERE room_id = ? AND chest_id = ? AND (? OR chest_kind = ? OR transaction_key <> 0)",
            (
                query.room,
                query.chest.get(),
                keeps.is_none(),
                keeps.unwrap_or_default(),
            ),
        )?
    } else if let Some(keeps) = keeps {
        conn.exec(
            "SELECT id, transaction_key FROM wired_chest_transactions \
             WHERE room_id = ? AND chest_kind = ?",
            (query.room, keeps),
        )?
    } else {
        conn.exec(
            "SELECT id, transaction_key FROM wired_chest_transactions WHERE room_id = ?",
            (query.room,),
        )?
    };
    if is_of_one_chest && let Some(keeps) = keeps {
        // Those that other chests had a part in as well count if one of all those is for that.
        let such: HashSet<i64> = conn.exec_fold(
            "SELECT transaction_key FROM wired_chest_transactions \
             WHERE room_id = ? AND chest_kind = ? AND transaction_key <> 0",
            (query.room, keeps),
            HashSet::new(),
            |mut such, key: i64| {
                such.insert(key);
                such
            },
        )?;
        firsts.retain(|(_, key)| *key == 0 || such.contains(key));
    }
    firsts.sort_unstable_by_key(|&(id, key)| (key, id));
    firsts.dedup_by(|(_, key), (_, before)| *key != 0 && key == before);
    firsts.sort_unstable_by_key(|&(id, _)| Reverse(id));
    Ok(firsts)
}

/// What was done, by the lines that stand for it.
fn summaries(conn: &mut Conn, query: &Query, firsts: &[First]) -> Result<Vec<Summary>, StoreError> {
    if firsts.is_empty() {
        return Ok(Vec::new());
    }
    let is_alone = |(_, key): &&First| *key == 0;
    let (alone, together): (Vec<_>, Vec<_>) = firsts.iter().partition(is_alone);
    let alone: Vec<Value> = alone.iter().map(|(id, _)| id.into()).collect();
    let together: Vec<Value> = together.iter().map(|(_, key)| key.into()).collect();
    let mut found = Vec::new();
    for (which, numbers) in [("id", alone), ("transaction_key", together)] {
        if numbers.is_empty() {
            continue;
        }
        let marks = vec!["?"; numbers.len()].join(", ");
        let about = query.about.map_or("", |_| " AND chest_kind = ?");
        let mut values = vec![Value::from(query.room)];
        values.extend(numbers);
        values.extend(query.about.map(|keeps| Value::from(keeps.number())));
        let rows: Vec<mysql::Row> = conn.exec(
            format!(
                "SELECT MIN(id) AS deed, MAX(method) AS method, MAX(source) AS source, \
                     MAX(definition_info) AS about, MAX(user_id) AS user, MAX(user_name) AS name, \
                     MAX(timestamp) AS at, COUNT(DISTINCT chest_id) AS chests, \
                     CAST(SUM(IF(chest_kind = 1, withdrawn, 0)) AS SIGNED) AS furniture_out, \
                     CAST(SUM(IF(chest_kind = 1, deposited, 0)) AS SIGNED) AS furniture_in, \
                     CAST(SUM(IF(chest_kind = 0, withdrawn, 0)) AS SIGNED) AS coins_out, \
                     CAST(SUM(IF(chest_kind = 0, deposited, 0)) AS SIGNED) AS coins_in \
                 FROM wired_chest_transactions WHERE room_id = ? AND {which} IN ({marks}){about} \
                 GROUP BY {which}"
            ),
            values,
        )?;
        for row in rows {
            found.push(summary(query.room, &mut Columns(row))?);
        }
    }
    found.sort_by_key(|deed| Reverse(deed.id));
    Ok(found)
}

/// What has come of giving back what was in a chest.
pub(crate) enum Release {
    /// Whoever it belonged to has it, if there was anything in it and somebody to have it.
    Done(Option<(i32, Emptied)>),
    /// They cannot have it, and what has been done so far has to be undone.
    Refused,
}

/// Gives everything in a chest to whoever it belongs to, and forgets the chest. Says who has what now, if there was
/// anything in it. Nothing becomes of one that is nobody's.
pub(crate) fn release(conn: &mut Conn, chest: i32) -> Result<Option<(i32, Emptied)>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    if let Release::Done(released) = release_within(&mut work, chest)? {
        work.commit()?;
        return Ok(released);
    }
    work.rollback()?;
    Ok(None)
}

/// The same as [`release`] with whatever else is to be done together.
pub(crate) fn release_within(work: &mut Work<'_>, chest: i32) -> Result<Release, StoreError> {
    let found: Option<(i32, i32)> = work.exec_first(
        "SELECT coins, owner_id FROM wired_chests WHERE item_id = ? FOR UPDATE",
        (chest,),
    )?;
    let Some((coins, last_owner)) = found else {
        return Ok(Release::Done(None));
    };
    let mut released = None;
    let items: Vec<i32> = work.exec(
        "SELECT id FROM wired_chest_items WHERE chest_id = ? ORDER BY sequence, id FOR UPDATE",
        (chest,),
    )?;
    if coins > 0 || !items.is_empty() {
        let owner: Option<i32> = work.exec_first(
            "SELECT u.id FROM users u WHERE u.id IN \
                 (COALESCE((SELECT i.user_id FROM items i WHERE i.id = ?), 0), ?) \
             ORDER BY u.id = ? LIMIT 1",
            (chest, last_owner, last_owner),
        )?;
        let Some(owner) = owner else {
            tracing::warn!(chest, "what is in a chest is nobody's, and stays there");
            return Ok(Release::Done(None));
        };
        let payment = (coins > 0).then(|| Payment::AtOnce(refund(chest, owner, coins)));
        let emptying = Emptying {
            user: owner,
            parts: vec![Part {
                chest: ItemId::new(chest),
                items,
                coins,
            }],
            payment,
        };
        let Some(emptied) = empty_within(work, &emptying)? else {
            tracing::error!(chest, owner, "what is in a chest cannot be given back");
            return Ok(Release::Refused);
        };
        released = Some((owner, emptied));
    }
    work.exec_drop("DELETE FROM wired_chests WHERE item_id = ?", (chest,))?;
    Ok(Release::Done(released))
}

fn refund(chest: i32, owner: i32, coins: i32) -> Booking {
    Booking {
        name: Name::New(format!("wired-chest-release:{chest}"), String::new()),
        user: owner,
        // Nobody does it.
        by: None,
        what: "wired_chest_release",
        reason: "wired.chest.release_refund".to_owned(),
        currency: Currency::CREDITS,
        amount: coins,
        item: Some(chest),
        note: "Wired chest deleted: its coins went back to the owner".to_owned(),
    }
}

/// Has everything change hands, or says that it cannot.
fn settle_within(
    work: &mut Work<'_>,
    settlement: &Settlement,
) -> Result<Option<Vec<Emptied>>, StoreError> {
    for filling in &settlement.fillings {
        let filled = fill_within(work, filling)?;
        if filled.is_none_or(|filled| filled.len() != filling.items.len()) {
            return Ok(None);
        }
    }
    let mut settled = Vec::with_capacity(settlement.emptyings.len());
    for emptying in &settlement.emptyings {
        let Some(emptied) = empty_within(work, emptying)? else {
            return Ok(None);
        };
        settled.push(emptied);
    }
    Ok(Some(settled))
}

/// Puts what somebody has into a chest, and says which of it is in there now. `None` if nothing can go in.
fn fill_within(work: &mut Work<'_>, filling: &Filling) -> Result<Option<Vec<i32>>, StoreError> {
    let chest = filling.page.chest.get();
    let stands: Option<i32> =
        work.exec_first("SELECT id FROM items WHERE id = ? FOR UPDATE", (chest,))?;
    if stands.is_none() {
        return Ok(None);
    }
    work.exec_drop(NEW_CHEST, new_chest(&filling.page))?;
    let mut there = Vec::new();
    for ids in filling.items.chunks(AT_ONCE) {
        let theirs: Vec<i32> = work.exec(
            format!(
                "SELECT id FROM items WHERE user_id = ? AND room_id = 0 AND id IN ({}) FOR UPDATE",
                marks(ids)
            ),
            with([filling.user.into()], ids),
        )?;
        there.extend(theirs);
    }
    let is_for_coins = filling.page.keeps == Keeps::Coins;
    if is_for_coins && there.len() != filling.items.len() {
        return Ok(None);
    }
    for ids in there.chunks(AT_ONCE) {
        if !is_for_coins {
            work.exec_drop(
                format!(
                    "INSERT INTO wired_chest_items (id, chest_id, sequence, {MAKE}) \
                     SELECT id, ?, ?, item_id, COALESCE(extra_data, ''), \
                         COALESCE(wired_data, ''), COALESCE(limited_data, '0:0'), \
                         COALESCE(guild_id, 0), COALESCE(expires, 0), \
                         COALESCE(allow_underpass, 0) \
                     FROM items WHERE id IN ({})",
                    marks(ids)
                ),
                with([chest.into(), filling.batch.into()], ids),
            )?;
        }
        work.exec_drop(
            format!("DELETE FROM items WHERE id IN ({})", marks(ids)),
            with([], ids),
        )?;
    }
    if is_for_coins {
        work.exec_drop(
            "UPDATE wired_chests SET coins = coins + ? WHERE item_id = ?",
            (filling.coins, chest),
        )?;
    }
    Ok(Some(there))
}

fn empty_within(work: &mut Work<'_>, emptying: &Emptying) -> Result<Option<Emptied>, StoreError> {
    let mut emptied = Emptied::default();
    for part in &emptying.parts {
        let chest = part.chest.get();
        if part.coins > 0 {
            let taken = work
                .exec_iter(
                    "UPDATE wired_chests SET coins = coins - ? WHERE item_id = ? AND coins >= ?",
                    (part.coins, chest, part.coins),
                )?
                .affected_rows();
            if taken != 1 {
                return Ok(None);
            }
        }
        let mut out = Vec::with_capacity(part.items.len());
        for ids in part.items.chunks(AT_ONCE) {
            if !move_out(work, emptying.user, chest, ids, &mut out)? {
                return Ok(None);
            }
        }
        emptied.items.extend(furniture::several(work, &out)?);
    }
    match &emptying.payment {
        None => {}
        Some(Payment::AtOnce(booking)) => {
            let Verdict::Done(lines) = book_within(work, std::slice::from_ref(booking))? else {
                return Ok(None);
            };
            emptied.line = lines.into_iter().next();
        }
        Some(Payment::InWindow(row, coins)) => {
            work.exec_drop(
                "INSERT INTO users_wired_earnings (user_id, category, credits) VALUES (?, ?, ?) \
                 ON DUPLICATE KEY UPDATE credits = LEAST(credits + VALUES(credits), 2147483647)",
                (emptying.user, row.key(), coins),
            )?;
            emptied.waits = Some(*row);
        }
    }
    Ok(Some(emptied))
}

/// Makes furniture in a chest somebody's, and adds the numbers it has from then on. Says whether all of it was in there.
fn move_out(
    work: &mut Work<'_>,
    user: i32,
    chest: i32,
    ids: &[i32],
    out: &mut Vec<i32>,
) -> Result<bool, StoreError> {
    let taken: Vec<i32> = work.exec(
        format!("SELECT id FROM items WHERE id IN ({})", marks(ids)),
        with([], ids),
    )?;
    let free: Vec<i32> = ids
        .iter()
        .copied()
        .filter(|id| !taken.contains(id))
        .collect();
    let mut moved = 0_u64;
    if !free.is_empty() {
        let came = work.exec_iter(
            format!(
                "INSERT INTO items (id, user_id, room_id, {MAKE}) \
                 SELECT id, ?, 0, {MAKE} FROM wired_chest_items WHERE chest_id = ? AND id IN ({})",
                marks(&free)
            ),
            with([user.into(), chest.into()], &free),
        )?;
        moved = moved.saturating_add(came.affected_rows());
    }
    out.extend(free);
    // Something else goes by the number that these had.
    for id in taken {
        let came = work.exec_iter(
            format!(
                "INSERT INTO items (user_id, room_id, {MAKE}) \
                 SELECT ?, 0, {MAKE} FROM wired_chest_items WHERE chest_id = ? AND id = ?"
            ),
            (user, chest, id),
        )?;
        moved = moved.saturating_add(came.affected_rows());
        out.push(id_of(&came));
    }
    let gone = work
        .exec_iter(
            format!(
                "DELETE FROM wired_chest_items WHERE chest_id = ? AND id IN ({})",
                marks(ids)
            ),
            with([chest.into()], ids),
        )?
        .affected_rows();
    let all = u64::try_from(ids.len()).unwrap_or(u64::MAX);
    Ok(moved == all && gone == all)
}

/// The chests among the copies that some condition holds for, by their numbers.
pub(crate) fn chests<C: Queryable>(
    conn: &mut Prepared<C>,
    which: &str,
    of: Params,
) -> Result<HashMap<i32, StoredChest>, StoreError> {
    let rows: Vec<(i32, i32, i32, String)> = conn.exec(
        format!(
            "SELECT c.item_id, c.coins, c.capacity_level, c.settings \
             FROM wired_chests c INNER JOIN items i ON i.id = c.item_id WHERE {which}"
        ),
        of.clone(),
    )?;
    if rows.is_empty() {
        return Ok(HashMap::new());
    }
    let mut chests: HashMap<i32, StoredChest> = rows
        .into_iter()
        .map(|(id, coins, level, settings)| {
            let chest = StoredChest {
                level,
                coins,
                settings,
                furniture: Vec::new(),
            };
            (id, chest)
        })
        .collect();
    let rows: Vec<(i32, i32, i64, i32, String, String)> = conn.exec(
        format!(
            "SELECT s.chest_id, s.id, s.sequence, s.item_id, s.extra_data, s.limited_data \
             FROM wired_chest_items s INNER JOIN items i ON i.id = s.chest_id WHERE {which} \
             ORDER BY s.sequence, s.id"
        ),
        of,
    )?;
    for (chest, id, batch, article, state, limited) in rows {
        if let Some(chest) = chests.get_mut(&chest) {
            chest.furniture.push(StoredPiece {
                id,
                batch,
                article,
                state,
                limited: furniture::limited_of(&limited),
            });
        }
    }
    Ok(chests)
}

fn new_chest(page: &Page) -> Params {
    params! {
        "chest" => page.chest.get(),
        "keeps" => page.keeps.number(),
        "level" => page.level,
        "settings" => &page.settings,
    }
}

fn keeps(number: i32) -> Keeps {
    if number == Keeps::Furniture.number() {
        Keeps::Furniture
    } else {
        Keeps::Coins
    }
}

fn summary(room: i32, row: &mut Columns) -> Result<Summary, StoreError> {
    let is_by_wired = row.get::<i32>("source")? == 1;
    Ok(Summary {
        id: row.get("deed")?,
        room,
        method: method(row.get("method")?, is_by_wired),
        about: row.get("about")?,
        user: row.get("user")?,
        name: row.get("name")?,
        at: row.get("at")?,
        chests: row.get("chests")?,
        furniture: (row.get("furniture_out")?, row.get("furniture_in")?),
        coins: (row.get("coins_out")?, row.get("coins_in")?),
    })
}

fn line(room: i32, row: &mut Columns) -> Result<(i32, Line), StoreError> {
    let taken: i32 = row.get("withdrawn")?;
    let given: i32 = row.get("deposited")?;
    let is_out = row.get::<i32>("transaction_type")? == 1;
    let line = Line {
        room,
        chest: ItemId::new(row.get("chest_id")?),
        keeps: keeps(row.get("chest_kind")?),
        user: row.get("user_id")?,
        name: row.get("user_name")?,
        amount: if is_out {
            taken.saturating_neg()
        } else {
            given
        },
        is_by_wired: row.get::<i32>("source")? == 1,
        goods: row.get_or("details", String::new())?,
        at: row.get("timestamp")?,
        part_of: Some(Deed {
            key: row.get("transaction_key")?,
            method: row.get("method")?,
            about: row.get("definition_info")?,
        }),
    };
    Ok((row.get("id")?, line))
}

/// A mark for each of these.
fn marks(ids: &[i32]) -> String {
    vec!["?"; ids.len()].join(", ")
}

/// What the marks stand for: these first, and then the numbers.
fn with<const N: usize>(first: [Value; N], ids: &[i32]) -> Vec<Value> {
    first
        .into_iter()
        .chain(ids.iter().map(|&id| id.into()))
        .collect()
}

fn shorten(text: &str, length: usize) -> String {
    text.chars().take(length).collect()
}
