//! Making rooms and being rid of them, and which ones people like.

use mysql::{PooledConn, params};
use polaris_persistence::Prepared;

use super::{NewRoom, Plan};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// The hotel's floor plans.
pub(crate) fn plans(conn: &mut Conn) -> Result<Vec<Plan>, StoreError> {
    let rows: Vec<mysql::Row> = conn.exec("SELECT name, club_only FROM room_models", ())?;
    let plans = rows.into_iter().map(|row| {
        let mut row = Columns(row);
        Ok(Plan {
            name: row.get("name")?,
            is_for_club: row.flag("club_only")?,
        })
    });
    plans.collect()
}

/// How many rooms somebody has.
pub(crate) fn count(conn: &mut Conn, owner: i32) -> Result<i32, StoreError> {
    let count = conn.exec_first("SELECT COUNT(*) FROM rooms WHERE owner_id = ?", (owner,))?;
    Ok(count.unwrap_or(0))
}

/// Makes a room, and says which it is.
pub(crate) fn create(conn: &mut Conn, room: &NewRoom, now: i64) -> Result<i32, StoreError> {
    let made = conn.exec_iter(
        "INSERT INTO rooms (owner_id, owner_name, name, description, model, users_max, category, \
             trade_mode, date_created) \
         VALUES (:owner, :owner_name, :name, :description, :plan, :max_users, :category, \
             :trade_mode, :now)",
        params! {
            "owner" => room.owner,
            "owner_name" => &room.owner_name,
            "name" => &room.wish.name,
            "description" => &room.wish.description,
            "plan" => &room.wish.plan,
            "max_users" => room.wish.max_users,
            "category" => room.wish.category,
            "trade_mode" => room.wish.trade_mode,
            "now" => now,
        },
    )?;
    let id = made.last_insert_id();
    id.and_then(|id| i32::try_from(id).ok())
        .ok_or_else(|| StoreError::Column {
            column: "id",
            problem: format!("a new room has {id:?} for a number"),
        })
}

/// Is rid of what is in a room on loan from a builders' club: it goes back to nobody.
pub(crate) fn end_loans(conn: &mut Conn, room: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE i, b FROM items i JOIN builders_club_items b ON b.item_id = i.id \
         WHERE i.room_id = ?",
        (room,),
    )?)
}

/// Is rid of a room, and of all that was written down about it.
pub(crate) fn delete(conn: &mut Conn, room: i32) -> Result<(), StoreError> {
    for statement in [
        "DELETE FROM rooms WHERE id = ?",
        "DELETE FROM room_models_custom WHERE id = ?",
        "DELETE v FROM room_competition_votes v \
             JOIN room_competition_entries e ON e.id = v.entry_id WHERE e.room_id = ?",
        "DELETE FROM room_competition_entries WHERE room_id = ?",
        "UPDATE users SET home_room = 0 WHERE home_room = ?",
        "DELETE FROM room_rights WHERE room_id = ?",
        "DELETE FROM room_votes WHERE room_id = ?",
        "DELETE FROM room_wordfilter WHERE room_id = ?",
        "DELETE FROM room_bans WHERE room_id = ?",
        "DELETE FROM users_favorite_rooms WHERE room_id = ?",
        "DELETE FROM room_furni_wired_variables WHERE room_id = ?",
        "DELETE FROM room_user_wired_variables WHERE room_id = ?",
        "DELETE FROM room_wired_variables WHERE room_id = ?",
        "DELETE FROM room_wired_array_values WHERE room_id = ?",
    ] {
        conn.exec_drop(statement, (room,))?;
    }
    Ok(())
}

/// Writes down what a room is listed under, and who may trade in it.
pub(crate) fn classify(
    conn: &mut Conn,
    room: i32,
    category: i32,
    trade_mode: i32,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE rooms SET category = ?, trade_mode = ? WHERE id = ?",
        (category, trade_mode, room),
    )?)
}

/// Writes down that somebody likes a room.
pub(crate) fn like(conn: &mut Conn, room: i32, user: i32) -> Result<(), StoreError> {
    conn.exec_drop("UPDATE rooms SET score = score + 1 WHERE id = ?", (room,))?;
    Ok(conn.exec_drop(
        "INSERT INTO room_votes (user_id, room_id) VALUES (?, ?)",
        (user, room),
    )?)
}

/// Writes down which room somebody calls home.
pub(crate) fn set_home(conn: &mut Conn, user: i32, room: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop("UPDATE users SET home_room = ? WHERE id = ?", (room, user))?)
}

/// Somebody's favourites.
pub(crate) fn favourites(conn: &mut Conn, user: i32) -> Result<Vec<i32>, StoreError> {
    Ok(conn.exec(
        "SELECT room_id FROM users_favorite_rooms WHERE user_id = ? ORDER BY room_id",
        (user,),
    )?)
}

/// Writes down whether a room is one of somebody's favourites.
pub(crate) fn set_favourite(
    conn: &mut Conn,
    user: i32,
    room: i32,
    is_one: bool,
) -> Result<(), StoreError> {
    let statement = if is_one {
        "INSERT IGNORE INTO users_favorite_rooms (user_id, room_id) VALUES (?, ?)"
    } else {
        "DELETE FROM users_favorite_rooms WHERE user_id = ? AND room_id = ?"
    };
    Ok(conn.exec_drop(statement, (user, room))?)
}
