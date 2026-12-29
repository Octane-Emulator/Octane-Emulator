//! The variables of rooms that are for good.

use std::collections::BTreeMap;

use mysql::prelude::Queryable;
use mysql::{PooledConn, Row, TxOpts, Value, params};
use polaris_game::furniture::wired::{Holder, Rows, StoredRows};
use polaris_game::{Face, Held, ItemId, Keeper, TableEntry, VariableEntry};
use polaris_persistence::Prepared;

use super::{Masks, Remembered, RememberedTable};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// What furniture, people and the room itself have. Nobody and nothing has the number the room is given.
const VARIABLES: &str = "\
    SELECT 0 AS sort, furni_id AS keeper, variable_item_id, value, created_at, updated_at \
        FROM room_furni_wired_variables WHERE room_id = :room \
    UNION ALL \
    SELECT 1, user_id, variable_item_id, value, created_at, updated_at \
        FROM room_user_wired_variables WHERE room_id = :room \
    UNION ALL \
    SELECT 2, 0, variable_item_id, value, created_at, updated_at \
        FROM room_wired_variables WHERE room_id = :room \
    ORDER BY sort, keeper, variable_item_id";

/// Writes down who may do what with the boxes in a room, and by which clocks they go.
pub(crate) fn set_rules(
    conn: &mut Conn,
    room: i32,
    masks: Masks,
    timezone: &str,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO room_wired_settings (room_id, inspect_mask, modify_mask, timezone) \
         VALUES (?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE inspect_mask = VALUES(inspect_mask), \
             modify_mask = VALUES(modify_mask), timezone = VALUES(timezone)",
        (room, masks.inspect, masks.modify, timezone),
    )?)
}

/// How many people are looked up at once.
const PEOPLE_AT_ONCE: usize = 300;

/// Who some users are.
pub(crate) fn faces(conn: &mut Conn, users: &[i32]) -> Result<Vec<Face>, StoreError> {
    let mut faces = Vec::new();
    for users in users.chunks(PEOPLE_AT_ONCE) {
        let places = vec!["?"; users.len()].join(", ");
        let query = format!("SELECT id, username, look FROM users WHERE id IN ({places})");
        let users: Vec<Value> = users.iter().map(|&user| user.into()).collect();
        let found: Vec<Row> = conn.exec(query, users)?;
        for row in found {
            let mut row = Columns(row);
            faces.push(Face {
                user: row.get("id")?,
                name: row.get("username")?,
                figure: row.get::<Option<String>>("look")?.unwrap_or_default(),
            });
        }
    }
    Ok(faces)
}

/// Everything in a room that has a variable for good, and what it is for it.
pub(crate) fn in_room(conn: &mut Conn, room: i32) -> Result<Vec<Remembered>, StoreError> {
    let rows: Vec<Row> = conn.exec(VARIABLES, params! { "room" => room })?;
    rows.into_iter()
        .map(|row| remembered(&mut Columns(row)))
        .collect()
}

/// Writes down what has become of a variable.
pub(crate) fn note(conn: &mut Conn, room: i32, entry: VariableEntry) -> Result<(), StoreError> {
    match entry {
        VariableEntry::Kept(keeper, variable, held) => keep(conn, room, (keeper, variable), held),
        VariableEntry::Lost(keeper, variable) => lose(conn, room, (keeper, variable)),
        VariableEntry::Tabled(keeper, variable, entry) => {
            keep_table(conn, room, (keeper, variable), &entry)
        }
        VariableEntry::Untabled(keeper, variable) => Ok(conn.exec_drop(
            "DELETE FROM room_wired_array_values \
             WHERE room_id = ? AND variable_item_id = ? AND owner_type = ? AND owner_id = ?",
            header(room, (keeper, variable)),
        )?),
        VariableEntry::Gone(variable, holder) => {
            forget(conn, room, variable, holder)?;
            Ok(conn.exec_drop(
                "DELETE FROM room_wired_array_values \
                 WHERE room_id = ? AND variable_item_id = ? AND owner_type = ?",
                (room, variable.get(), holder.number_on_a_table()),
            )?)
        }
    }
}

/// Writes down what has become of a variable that is no table. One that is, is left out.
pub(crate) fn note_value<C: Queryable>(
    conn: &mut Prepared<C>,
    room: i32,
    entry: &VariableEntry,
) -> Result<(), StoreError> {
    match *entry {
        VariableEntry::Kept(keeper, variable, held) => keep(conn, room, (keeper, variable), held),
        VariableEntry::Lost(keeper, variable) => lose(conn, room, (keeper, variable)),
        _ => Ok(()),
    }
}

/// What a table is known by: the room, the box that makes it, and what has it. The room has its own number there.
fn header(room: i32, (keeper, variable): (Keeper, ItemId)) -> (i32, i32, i32, i32) {
    let owner = match keeper {
        Keeper::Somebody(id) => id,
        Keeper::Piece(id) => id.get(),
        Keeper::Room => room,
    };
    let sort = keeper.holder().number_on_a_table();
    (room, variable.get(), sort, owner)
}

/// The tables in a room, or those of one variable, each with one row of it. A table with nothing in it has none.
const TABLES: &str = "\
    SELECT t.variable_item_id, t.owner_type, t.owner_id, t.logical_length, e.entry_index, e.entry_data \
        FROM room_wired_array_values t \
        LEFT JOIN room_wired_array_entries e ON e.room_id = t.room_id \
            AND e.variable_item_id = t.variable_item_id \
            AND e.owner_type = t.owner_type AND e.owner_id = t.owner_id \
        WHERE t.room_id = :room AND (:item = 0 OR t.variable_item_id = :item) \
        ORDER BY t.variable_item_id, t.owner_type, t.owner_id, e.entry_index";

/// Everything in a room that has a table for good, and what is in it. If a box is named it is only those it makes.
pub(crate) fn tables(
    conn: &mut Conn,
    room: i32,
    variable: Option<ItemId>,
) -> Result<Vec<RememberedTable>, StoreError> {
    let item = variable.map_or(0, ItemId::get);
    let rows: Vec<Row> = conn.exec(TABLES, params! { "room" => room, "item" => item })?;
    let mut tables: Vec<RememberedTable> = Vec::new();
    for row in rows {
        let mut row = Columns(row);
        let owner: i32 = row.get("owner_id")?;
        let keeper = match row.get::<i32>("owner_type")? {
            0 => Keeper::Piece(ItemId::new(owner)),
            1 => Keeper::Room,
            _ => Keeper::Somebody(owner),
        };
        let variable = ItemId::new(row.get("variable_item_id")?);
        let is_it = |table: &RememberedTable| (table.0, table.1) == (keeper, variable);
        if !tables.last().is_some_and(is_it) {
            let length = row.get("logical_length")?;
            let rows = Vec::new();
            tables.push((keeper, variable, StoredRows { length, rows }));
        }
        let place: Option<i32> = row.get("entry_index")?;
        let numbers: Option<String> = row.get("entry_data")?;
        if let (Some(place), Some(numbers), Some((.., table))) = (place, numbers, tables.last_mut())
        {
            // A row that cannot be made out has a column there is none like, and so the table does not fit.
            let numbers: BTreeMap<i32, i64> =
                serde_json::from_str(&numbers).unwrap_or_else(|_| BTreeMap::from([(0, 0)]));
            table.rows.push((place, numbers.into_iter().collect()));
        }
    }
    Ok(tables)
}

/// How many rows are written at once.
const ROWS_AT_ONCE: usize = 200;

/// Writes down a table, or as much of it as may have changed.
fn keep_table(
    conn: &mut Conn,
    room: i32,
    place: (Keeper, ItemId),
    entry: &TableEntry,
) -> Result<(), StoreError> {
    let table = &entry.table;
    let (room, variable, sort, owner) = header(room, place);
    // Only where rows follow one another is it said how many there are.
    let length = match table.layout().rows {
        Rows::Listed => table.len(),
        Rows::Placed => 0,
    };
    let mut work = conn.transaction(TxOpts::default())?;
    work.exec_drop(
        "INSERT INTO room_wired_array_values (room_id, variable_item_id, owner_type, owner_id, \
             logical_length, version, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, 1, ?, ?) \
         ON DUPLICATE KEY UPDATE logical_length = VALUES(logical_length), version = version + 1, \
             updated_at = VALUES(updated_at)",
        (room, variable, sort, owner, length, entry.at, entry.at),
    )?;
    let is_there = |place: &u16| table.row(*place).is_some();
    let (kept, gone): (Vec<u16>, Vec<u16>) = match &entry.touched {
        Some(touched) => touched.iter().partition(|place| is_there(place)),
        None => (table.rows().map(|(place, _)| place).collect(), Vec::new()),
    };
    // Where rows follow one another those that are gone are behind the last, and so is any that an earlier time has left.
    if entry.touched.is_none() || table.layout().rows == Rows::Listed {
        let from = if entry.touched.is_none() { 0 } else { length };
        work.exec_drop(
            "DELETE FROM room_wired_array_entries WHERE room_id = ? AND variable_item_id = ? \
                 AND owner_type = ? AND owner_id = ? AND entry_index >= ?",
            (room, variable, sort, owner, from),
        )?;
    } else if !gone.is_empty() {
        let marks = vec!["?"; gone.len()].join(", ");
        let places = gone.iter().map(|&place| i32::from(place));
        let values = [room, variable, sort, owner].into_iter().chain(places);
        let values: Vec<Value> = values.map(Value::from).collect();
        work.exec_drop(
            format!(
                "DELETE FROM room_wired_array_entries WHERE room_id = ? AND variable_item_id = ? \
                 AND owner_type = ? AND owner_id = ? AND entry_index IN ({marks})"
            ),
            values,
        )?;
    }
    for kept in kept.chunks(ROWS_AT_ONCE) {
        let marks = vec!["(?, ?, ?, ?, ?, ?)"; kept.len()].join(", ");
        let mut values: Vec<Value> = Vec::with_capacity(kept.len() * 6);
        for place in kept {
            let row = table.row(*place);
            let numbers = row.map(|row| table.numbers(row).collect::<BTreeMap<i32, i64>>());
            let numbers = serde_json::to_string(&numbers.unwrap_or_default());
            let place = [room, variable, sort, owner, i32::from(*place)];
            values.extend(place.map(Value::from));
            values.push(numbers.unwrap_or_default().into());
        }
        work.exec_drop(
            format!(
                "INSERT INTO room_wired_array_entries (room_id, variable_item_id, owner_type, owner_id, \
                     entry_index, entry_data) \
                 VALUES {marks} ON DUPLICATE KEY UPDATE entry_data = VALUES(entry_data)"
            ),
            values,
        )?;
    }
    Ok(work.commit()?)
}

fn keep<C: Queryable>(
    conn: &mut Prepared<C>,
    room: i32,
    (keeper, variable): (Keeper, ItemId),
    held: Held,
) -> Result<(), StoreError> {
    let variable = variable.get();
    let Held {
        number,
        since,
        changed,
    } = held;
    let (query, keeper) = match keeper {
        Keeper::Room => {
            // Its numbers are never nothing.
            let number = number.unwrap_or_default();
            return Ok(conn.exec_drop(
                "INSERT INTO room_wired_variables \
                     (room_id, variable_item_id, value, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?) \
                 ON DUPLICATE KEY UPDATE value = VALUES(value), created_at = VALUES(created_at), \
                     updated_at = VALUES(updated_at)",
                (room, variable, number, since, changed),
            )?);
        }
        Keeper::Piece(id) => (
            "INSERT INTO room_furni_wired_variables \
                 (room_id, furni_id, variable_item_id, value, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE value = VALUES(value), created_at = VALUES(created_at), \
                 updated_at = VALUES(updated_at)",
            id.get(),
        ),
        Keeper::Somebody(id) => (
            "INSERT INTO room_user_wired_variables \
                 (room_id, user_id, variable_item_id, value, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?) \
             ON DUPLICATE KEY UPDATE value = VALUES(value), created_at = VALUES(created_at), \
                 updated_at = VALUES(updated_at)",
            id,
        ),
    };
    let values = (room, keeper, variable, number, since, changed);
    Ok(conn.exec_drop(query, values)?)
}

fn lose<C: Queryable>(
    conn: &mut Prepared<C>,
    room: i32,
    (keeper, variable): (Keeper, ItemId),
) -> Result<(), StoreError> {
    let (query, keeper) = match keeper {
        Keeper::Room => return forget(conn, room, variable, Holder::Room),
        Keeper::Piece(id) => (
            "DELETE FROM room_furni_wired_variables \
             WHERE room_id = ? AND furni_id = ? AND variable_item_id = ?",
            id.get(),
        ),
        Keeper::Somebody(id) => (
            "DELETE FROM room_user_wired_variables \
             WHERE room_id = ? AND user_id = ? AND variable_item_id = ?",
            id,
        ),
    };
    Ok(conn.exec_drop(query, (room, keeper, variable.get()))?)
}

fn forget<C: Queryable>(
    conn: &mut Prepared<C>,
    room: i32,
    variable: ItemId,
    holder: Holder,
) -> Result<(), StoreError> {
    let query = match holder {
        Holder::Furni => {
            "DELETE FROM room_furni_wired_variables WHERE room_id = ? AND variable_item_id = ?"
        }
        Holder::User => {
            "DELETE FROM room_user_wired_variables WHERE room_id = ? AND variable_item_id = ?"
        }
        Holder::Room => {
            "DELETE FROM room_wired_variables WHERE room_id = ? AND variable_item_id = ?"
        }
        // What goes with an occasion is never written down.
        Holder::Context => return Ok(()),
    };
    Ok(conn.exec_drop(query, (room, variable.get()))?)
}

pub(crate) fn remembered(row: &mut Columns) -> Result<Remembered, StoreError> {
    let number: i32 = row.get("keeper")?;
    let keeper = match row.get::<i32>("sort")? {
        0 => Keeper::Piece(ItemId::new(number)),
        1 => Keeper::Somebody(number),
        _ => Keeper::Room,
    };
    let since = row.get_or("created_at", 0)?;
    let held = Held {
        number: row.get("value")?,
        since,
        changed: row.get_or("updated_at", since)?,
    };
    Ok((keeper, ItemId::new(row.get("variable_item_id")?), held))
}
