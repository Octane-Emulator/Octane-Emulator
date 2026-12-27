//! Who has rights in rooms, and who is banned from them.

use mysql::{PooledConn, params};
use polaris_persistence::Prepared;

use super::packet::Named;
use crate::store::StoreError;

type Conn = Prepared<PooledConn>;

/// Who has been given rights in a room, by name.
pub(crate) fn right_holders(conn: &mut Conn, room: i32) -> Result<Vec<Named>, StoreError> {
    Ok(conn.exec(
        "SELECT u.id, u.username FROM users u \
         WHERE u.id IN (SELECT user_id FROM room_rights WHERE room_id = ?) \
         ORDER BY u.username, u.id",
        (room,),
    )?)
}

/// Gives somebody rights in a room, unless they have them.
pub(crate) fn give_rights(conn: &mut Conn, room: i32, user: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO room_rights (room_id, user_id) \
         SELECT :room, :user FROM DUAL WHERE NOT EXISTS \
             (SELECT 1 FROM room_rights WHERE room_id = :room AND user_id = :user)",
        params! { "room" => room, "user" => user },
    )?)
}

/// Takes somebody's rights in a room. Says whether they had any.
pub(crate) fn take_rights(conn: &mut Conn, room: i32, user: i32) -> Result<bool, StoreError> {
    let taken = conn.exec_iter(
        "DELETE FROM room_rights WHERE room_id = ? AND user_id = ?",
        (room, user),
    )?;
    Ok(taken.affected_rows() > 0)
}

/// Takes everybody's rights in a room. Says who had any.
pub(crate) fn take_all_rights(conn: &mut Conn, room: i32) -> Result<Vec<i32>, StoreError> {
    let users = conn.exec(
        "SELECT DISTINCT user_id FROM room_rights WHERE room_id = ? ORDER BY user_id",
        (room,),
    )?;
    conn.exec_drop("DELETE FROM room_rights WHERE room_id = ?", (room,))?;
    Ok(users)
}

/// Bans somebody from a room, unless they are for as long already.
pub(crate) fn ban(conn: &mut Conn, room: i32, user: i32, until: i64) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO room_bans (room_id, user_id, ends) \
         SELECT :room, :user, :until FROM DUAL WHERE NOT EXISTS \
             (SELECT 1 FROM room_bans \
              WHERE room_id = :room AND user_id = :user AND ends >= :until)",
        params! { "room" => room, "user" => user, "until" => until },
    )?)
}

/// Lets somebody into a room again.
pub(crate) fn pardon(conn: &mut Conn, room: i32, user: i32) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM room_bans WHERE room_id = ? AND user_id = ?",
        (room, user),
    )?)
}

/// Who is banned from a room now, by name.
pub(crate) fn banned(conn: &mut Conn, room: i32, now: i64) -> Result<Vec<Named>, StoreError> {
    Ok(conn.exec(
        "SELECT u.id, u.username FROM users u \
         WHERE u.id IN (SELECT user_id FROM room_bans WHERE room_id = ? AND ends > ?) \
         ORDER BY u.username, u.id",
        (room, now),
    )?)
}

/// The rank of a user. `None` when there is no such user.
pub(crate) fn rank_of(conn: &mut Conn, user: i32) -> Result<Option<i32>, StoreError> {
    Ok(conn.exec_first("SELECT u.`rank` FROM users u WHERE u.id = ?", (user,))?)
}

/// What a friend of somebody's is called. `None` when they are no friend.
pub(crate) fn friend(
    conn: &mut Conn,
    user: i32,
    friend: i32,
) -> Result<Option<String>, StoreError> {
    Ok(conn.exec_first(
        "SELECT u.username FROM users u \
         WHERE u.id = :friend AND EXISTS (SELECT 1 FROM messenger_friendships \
             WHERE (user_one_id = :user AND user_two_id = :friend) \
                OR (user_one_id = :friend AND user_two_id = :user))",
        params! { "user" => user, "friend" => friend },
    )?)
}
