//! Music in the tables `soundtracks`, `room_trax` and `trax_playlist`.

use mysql::prelude::Queryable;
use mysql::{PooledConn, TxOpts};
use polaris_game::ItemId;
use polaris_persistence::Prepared;

use super::{Pause, Song};
use crate::furniture::{StoredItem, table::one};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// The room that a disc is in which is in a jukebox.
const IN_A_JUKEBOX: i32 = -1;

/// All the songs there are.
pub(crate) fn songs(conn: &mut Conn) -> Result<Vec<Song>, StoreError> {
    let rows: Vec<mysql::Row> = conn.exec(
        "SELECT id, code, name, author, track, length FROM soundtracks ORDER BY id",
        (),
    )?;
    rows.into_iter()
        .map(|row| {
            let mut row = Columns(row);
            Ok(Song {
                id: row.get("id")?,
                code: row.get("code")?,
                name: row.get("name")?,
                author: row.get("author")?,
                notes: row.get("track")?,
                lasts: row.get("length")?,
            })
        })
        .collect()
}

/// The jukebox of a room, and what played when it closed.
pub(crate) fn in_room(conn: &mut Conn, room: i32) -> Result<Option<Pause>, StoreError> {
    let row: Option<mysql::Row> = conn.exec_first(
        "SELECT t.trax_item_id, t.playing_item_id, t.playing_position_ms, r.jukebox_active \
         FROM room_trax t INNER JOIN rooms r ON r.id = t.room_id WHERE t.room_id = ? LIMIT 1",
        (room,),
    )?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut row = Columns(row);
    let disc = ItemId::new(row.get("playing_item_id")?);
    let at: i32 = row.get("playing_position_ms")?;
    let has_played = row.flag("jukebox_active")?;
    Ok(Some(Pause {
        jukebox: ItemId::new(row.get("trax_item_id")?),
        played: has_played.then(|| (disc, u32::try_from(at).unwrap_or(0))),
    }))
}

/// Notes which jukebox is that of a room, if any is.
pub(crate) fn set_jukebox(
    conn: &mut Conn,
    room: i32,
    jukebox: Option<ItemId>,
) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    work.exec_drop("DELETE FROM room_trax WHERE room_id = ?", (room,))?;
    work.exec_drop(
        "UPDATE rooms SET jukebox_active = '0' WHERE id = ?",
        (room,),
    )?;
    if let Some(jukebox) = jukebox {
        work.exec_drop(
            "INSERT INTO room_trax (room_id, trax_item_id) VALUES (?, ?)",
            (room, jukebox.get()),
        )?;
    }
    Ok(work.commit()?)
}

/// Notes what plays in a room that closes.
pub(crate) fn keep_song(
    conn: &mut Conn,
    room: i32,
    playing: Option<(ItemId, u32)>,
) -> Result<(), StoreError> {
    conn.exec_drop(
        "UPDATE rooms SET jukebox_active = ? WHERE id = ?",
        (if playing.is_some() { "1" } else { "0" }, room),
    )?;
    if let Some((disc, at)) = playing {
        conn.exec_drop(
            "UPDATE room_trax SET playing_item_id = ?, playing_position_ms = ? WHERE room_id = ?",
            (disc.get(), at, room),
        )?;
    }
    Ok(())
}

/// The discs in a jukebox, in the order they went in.
pub(crate) fn discs_in(conn: &mut Conn, jukebox: ItemId) -> Result<Vec<StoredItem>, StoreError> {
    let listed: Vec<i32> = conn.exec(
        "SELECT item_id FROM trax_playlist WHERE trax_item_id = ?",
        (jukebox.get(),),
    )?;
    let mut discs = Vec::with_capacity(listed.len());
    for id in listed {
        let Some(disc) = one(conn, id)? else {
            continue;
        };
        if disc.place.room == IN_A_JUKEBOX {
            discs.push(disc);
        } else {
            unlist(conn, jukebox, ItemId::new(id))?;
        }
    }
    Ok(discs)
}

fn unlist<C: Queryable>(
    conn: &mut Prepared<C>,
    jukebox: ItemId,
    disc: ItemId,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM trax_playlist WHERE trax_item_id = ? AND item_id = ? LIMIT 1",
        (jukebox.get(), disc.get()),
    )?)
}

/// Notes that a disc is in a jukebox.
pub(crate) fn put_disc(conn: &mut Conn, jukebox: ItemId, disc: ItemId) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    work.exec_drop(
        "INSERT INTO trax_playlist (trax_item_id, item_id) VALUES (?, ?)",
        (jukebox.get(), disc.get()),
    )?;
    move_to(&mut work, disc, IN_A_JUKEBOX)?;
    Ok(work.commit()?)
}

/// Notes that a disc is out of a jukebox.
pub(crate) fn take_disc(conn: &mut Conn, jukebox: ItemId, disc: ItemId) -> Result<(), StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    unlist(&mut work, jukebox, disc)?;
    move_to(&mut work, disc, 0)?;
    Ok(work.commit()?)
}

fn move_to<C: Queryable>(
    conn: &mut Prepared<C>,
    disc: ItemId,
    room: i32,
) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE items SET room_id = ? WHERE id = ?",
        (room, disc.get()),
    )?)
}
