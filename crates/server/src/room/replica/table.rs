//! Making a room after another, in the database.

use std::collections::HashMap;

use mysql::{Transaction, TxOpts, params};
use octane_persistence::{PooledConn, Prepared};

use super::{Kept, Replica, repointed};
use crate::bundle::table::NOT_COPIED;
use crate::shop::till::id_of;
use crate::store::StoreError;

type Conn = Prepared<PooledConn>;
type Work<'a> = Prepared<Transaction<'a>>;

/// What a room has of its own: whose it is, and what it has earned.
const OWN_OF_ROOM: [&str; 12] = [
    "id",
    "owner_id",
    "owner_name",
    "users",
    "guild_id",
    "score",
    "is_public",
    "is_staff_picked",
    "promoted",
    "is_forsale",
    "poll_id",
    "date_created",
];

/// What a bot has of its own.
const OWN_OF_BOT: [&str; 3] = ["id", "user_id", "room_id"];

/// The columns that a copy has from the other, whichever there are in this hotel.
fn columns(work: &mut Work<'_>, table: &str, own: &[&str]) -> Result<String, StoreError> {
    let columns: Vec<String> = work.exec(
        "SELECT column_name FROM information_schema.columns \
         WHERE table_schema = DATABASE() AND table_name = ? ORDER BY ordinal_position",
        (table,),
    )?;
    let is_plain = |name: &str| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    let columns = columns.iter().filter(|name| {
        let is_own = own.contains(&name.to_ascii_lowercase().as_str());
        is_plain(name) && !is_own
    });
    let columns: Vec<String> = columns.map(|name| format!("`{name}`")).collect();
    Ok(columns.join(", "))
}

/// Whether a piece is one of a limited number, from what is written down of that.
fn is_limited(edition: &str) -> bool {
    let number = edition.split(':').next().unwrap_or_default().trim();
    number.parse::<i32>().is_ok_and(|number| number > 0)
}

/// Makes a room of somebody's own after another, and says its number. `None` when there is no such room.
pub(crate) fn copy(
    conn: &mut Conn,
    like: i32,
    (owner, name): (i32, &str),
) -> Result<Option<Replica>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let columns = columns(&mut work, "rooms", &OWN_OF_ROOM)?;
    let written = work.exec_iter(
        format!(
            "INSERT INTO rooms (owner_id, owner_name, {columns}) \
             SELECT ?, ?, {columns} FROM rooms WHERE id = ?"
        ),
        (owner, name, like),
    )?;
    let is_made = written.affected_rows() > 0;
    let room = id_of(&written);
    drop(written);
    if !is_made {
        work.rollback()?;
        return Ok(None);
    }
    let copies = furniture(&mut work, like, (owner, room))?;
    repoint(&mut work, (owner, room), &copies)?;
    wired(&mut work, like, room, &copies)?;
    work.exec_drop(
        "INSERT IGNORE INTO room_wordfilter (room_id, word) \
         SELECT ?, word FROM room_wordfilter WHERE room_id = ?",
        (room, like),
    )?;
    let bots = bots(&mut work, like, (owner, room))?;
    work.exec_drop(
        "INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) \
         SELECT :room, CONCAT('custom_', :room), door_x, door_y, door_dir, heightmap \
         FROM room_models_custom WHERE id = :like LIMIT 1",
        params! { room, like },
    )?;
    work.commit()?;
    Ok(Some(Replica {
        room,
        pieces: copies.len(),
        bots,
    }))
}

fn bots(work: &mut Work<'_>, like: i32, (owner, room): (i32, i32)) -> Result<u64, StoreError> {
    let columns = columns(work, "bots", &OWN_OF_BOT)?;
    let written = work.exec_iter(
        format!(
            "INSERT INTO bots (user_id, room_id, {columns}) \
             SELECT ?, ?, {columns} FROM bots WHERE room_id = ?"
        ),
        (owner, room, like),
    )?;
    Ok(written.affected_rows())
}

/// Keeps a room, with the furniture in it, as one that newcomers can begin with. `None` when there is no such room.
pub(crate) fn keep_as_template(conn: &mut Conn, room: i32) -> Result<Option<Kept>, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let written = work.exec_iter(
        "INSERT INTO room_templates (title, description, thumbnail, sort_order, enabled, name, \
             room_description, model, password, state, users_max, category, paper_floor, \
             paper_wall, paper_landscape, thickness_wall, thickness_floor, moodlight_data, \
             override_model, trade_mode) \
         SELECT name, description, '', 0, '1', name, description, model, password, state, \
             users_max, category, paper_floor, paper_wall, paper_landscape, thickness_wall, \
             thickness_floor, moodlight_data, override_model, trade_mode \
         FROM rooms WHERE id = ?",
        (room,),
    )?;
    let is_made = written.affected_rows() > 0;
    let template = id_of(&written);
    drop(written);
    if !is_made {
        work.rollback()?;
        return Ok(None);
    }
    work.exec_drop(
        "UPDATE room_templates t JOIN room_models_custom c ON c.id = ? \
         JOIN rooms r ON r.id = c.id AND r.override_model = '1' \
         SET t.heightmap = c.heightmap, t.door_x = c.door_x, t.door_y = c.door_y, \
             t.door_dir = c.door_dir \
         WHERE t.template_id = ?",
        (room, template),
    )?;
    let written = work.exec_iter(
        format!(
            "INSERT INTO room_templates_items \
                 (template_id, item_id, wall_pos, x, y, z, rot, extra_data, wired_data) \
             SELECT ?, item_id, COALESCE(wall_pos, ''), x, y, z, rot, COALESCE(extra_data, ''), \
                 COALESCE(wired_data, '') \
             FROM items WHERE room_id = ? AND item_id NOT IN ({NOT_COPIED})"
        ),
        (template, room),
    )?;
    let pieces = written.affected_rows();
    drop(written);
    let all: Option<u64> =
        work.exec_first("SELECT COUNT(*) FROM items WHERE room_id = ?", (room,))?;
    work.commit()?;
    Ok(Some(Kept {
        template,
        pieces,
        left_out: all.unwrap_or_default().saturating_sub(pieces),
    }))
}

/// Copies the furniture piece by piece, so that it is known which is a copy of which.
fn furniture(
    work: &mut Work<'_>,
    like: i32,
    (owner, room): (i32, i32),
) -> Result<HashMap<i32, i32>, StoreError> {
    let pieces: Vec<(i32, String)> = work.exec(
        format!(
            "SELECT id, limited_data FROM items \
             WHERE room_id = ? AND item_id NOT IN ({NOT_COPIED}) ORDER BY id"
        ),
        (like,),
    )?;
    let mut copies = HashMap::new();
    for (piece, edition) in pieces {
        if is_limited(&edition) {
            continue;
        }
        let written = work.exec_iter(
            "INSERT INTO items (user_id, room_id, item_id, wall_pos, x, y, z, rot, extra_data, \
                 wired_data, limited_data, guild_id, allow_underpass) \
             SELECT ?, ?, item_id, wall_pos, x, y, z, rot, extra_data, wired_data, '0:0', 0, \
                 allow_underpass \
             FROM items WHERE id = ?",
            (owner, room, piece),
        )?;
        copies.insert(piece, id_of(&written));
    }
    Ok(copies)
}

/// Has the wired boxes work on the copies.
fn repoint(
    work: &mut Work<'_>,
    (owner, room): (i32, i32),
    copies: &HashMap<i32, i32>,
) -> Result<(), StoreError> {
    let boxes: Vec<(i32, String)> = work.exec(
        "SELECT id, wired_data FROM items WHERE room_id = ? AND wired_data <> ''",
        (room,),
    )?;
    let boxes = boxes
        .iter()
        .filter_map(|(id, data)| Some((repointed(data, copies, owner)?, id)));
    Ok(work.exec_batch("UPDATE items SET wired_data = ? WHERE id = ?", boxes)?)
}

/// Copies who may see and change the wired of a room, and what its variables and those of its furniture are.
fn wired(
    work: &mut Work<'_>,
    like: i32,
    room: i32,
    copies: &HashMap<i32, i32>,
) -> Result<(), StoreError> {
    work.exec_drop(
        "INSERT IGNORE INTO room_wired_settings (room_id, inspect_mask, modify_mask, timezone) \
         SELECT ?, inspect_mask, modify_mask, timezone FROM room_wired_settings WHERE room_id = ?",
        (room, like),
    )?;
    let copy = |piece: i32| copies.get(&piece).copied();
    let values: Vec<(i32, i32)> = work.exec(
        "SELECT variable_item_id, value FROM room_wired_variables WHERE room_id = ?",
        (like,),
    )?;
    let values = values
        .into_iter()
        .filter_map(|(variable, value)| Some((room, copy(variable)?, value)));
    work.exec_batch(
        "INSERT IGNORE INTO room_wired_variables \
             (room_id, variable_item_id, value, created_at, updated_at) \
         VALUES (?, ?, ?, UNIX_TIMESTAMP(), UNIX_TIMESTAMP())",
        values,
    )?;
    let values: Vec<(i32, i32, Option<i32>)> = work.exec(
        "SELECT furni_id, variable_item_id, value FROM room_furni_wired_variables \
         WHERE room_id = ?",
        (like,),
    )?;
    let values = values
        .into_iter()
        .filter_map(|(piece, variable, value)| Some((room, copy(piece)?, copy(variable)?, value)));
    Ok(work.exec_batch(
        "INSERT IGNORE INTO room_furni_wired_variables \
             (room_id, furni_id, variable_item_id, value, created_at, updated_at) \
         VALUES (?, ?, ?, ?, UNIX_TIMESTAMP(), UNIX_TIMESTAMP())",
        values,
    )?)
}

#[cfg(test)]
mod tests {
    use super::is_limited;

    #[test]
    fn a_piece_with_a_number_is_one_of_so_many() {
        assert!(is_limited("3:100") && is_limited(" 1 :5") && is_limited("7"));
        assert!(!is_limited("0:0") && !is_limited("") && !is_limited("x:4"));
    }
}
