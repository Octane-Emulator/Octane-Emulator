//! What rooms let each other go by in the database.

use std::collections::HashMap;

use mysql::{Row, params};
use octane_game::furniture::wired::SharedId;
use octane_persistence::{PooledConn, Prepared};

use super::{NeighbourRoom, SharedValue};
use crate::furniture::{StoredItem, table as furniture};
use crate::store::{Columns, StoreError};
use crate::wired::table as wired;

type Conn = Prepared<PooledConn>;

/// What people have of a variable, and the room itself. Pets and bots have none of other rooms.
const SHARED: &str = "\
    SELECT 1 AS sort, user_id AS keeper, variable_item_id, value, created_at, updated_at \
        FROM room_user_wired_variables \
        WHERE room_id = :room AND variable_item_id = :item AND user_id > 0 \
    UNION ALL \
    SELECT 2, 0, variable_item_id, value, 0, updated_at \
        FROM room_wired_variables WHERE room_id = :room AND variable_item_id = :item \
    ORDER BY sort, keeper";

/// The rooms of somebody that have boxes in them of which others may go by something, but for one. Of those boxes there
/// are only the ones that somebody has set.
pub(crate) fn rooms(
    conn: &mut Conn,
    owner: i32,
    but: i32,
) -> Result<Vec<NeighbourRoom>, StoreError> {
    let mut offering: HashMap<i32, Vec<StoredItem>> = HashMap::new();
    for item in furniture::offered_by(conn, owner, but)? {
        offering.entry(item.place.room).or_default().push(item);
    }
    let rooms: Vec<Row> = conn.exec(
        "SELECT id, name FROM rooms WHERE owner_id = ? ORDER BY name, id",
        (owner,),
    )?;
    let mut found = Vec::with_capacity(offering.len());
    for row in rooms {
        let mut row = Columns(row);
        let room = row.get("id")?;
        if let Some(items) = offering.remove(&room) {
            found.push(NeighbourRoom {
                room,
                title: row.get_or("name", String::new())?,
                items,
            });
        }
    }
    Ok(found)
}

/// Whose a room is, if there is such a room.
pub(crate) fn owner_of(conn: &mut Conn, room: i32) -> Result<Option<i32>, StoreError> {
    Ok(conn.exec_first("SELECT owner_id FROM rooms WHERE id = ?", (room,))?)
}

/// What has a variable, and what it is for them.
pub(crate) fn shared(conn: &mut Conn, of: SharedId) -> Result<Vec<SharedValue>, StoreError> {
    let rows: Vec<Row> = conn.exec(
        SHARED,
        params! { "room" => of.room, "item" => of.item.get() },
    )?;
    let values = rows.into_iter().map(|row| {
        let (keeper, _, held) = wired::remembered(&mut Columns(row))?;
        Ok((keeper, held))
    });
    values.collect()
}
