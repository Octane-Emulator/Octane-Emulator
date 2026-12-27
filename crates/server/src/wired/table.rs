//! The variables of rooms that are for good.

use mysql::{PooledConn, Row, params};
use polaris_game::furniture::wired::Holder;
use polaris_game::{Held, ItemId, Keeper, VariableEntry};
use polaris_persistence::Prepared;

use super::Remembered;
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
        VariableEntry::Gone(variable, holder) => forget(conn, room, variable, holder),
    }
}

fn keep(
    conn: &mut Conn,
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

fn lose(
    conn: &mut Conn,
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

fn forget(conn: &mut Conn, room: i32, variable: ItemId, holder: Holder) -> Result<(), StoreError> {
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
