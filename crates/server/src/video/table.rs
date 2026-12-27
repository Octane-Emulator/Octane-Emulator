//! Which playlists there are for which screens, in the table `youtube_playlists`.

use mysql::PooledConn;
use polaris_persistence::Prepared;

use crate::store::StoreError;

type Conn = Prepared<PooledConn>;

/// All of them: the number of a sort of screen, or of one screen, and what a playlist is known by.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<(i32, String)>, StoreError> {
    Ok(conn.exec(
        "SELECT item_id, playlist_id FROM youtube_playlists ORDER BY item_id, `order`, playlist_id",
        (),
    )?)
}

/// Lists one more.
pub(crate) fn add(conn: &mut Conn, number: i32, playlist: &str) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "INSERT INTO youtube_playlists (item_id, playlist_id, `order`) VALUES (?, ?, 0)",
        (number, playlist),
    )?)
}
