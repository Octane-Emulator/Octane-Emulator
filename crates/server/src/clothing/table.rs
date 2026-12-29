//! Clothing in the tables `catalog_clothing` and `users_clothing`.

use mysql::{PooledConn, TxOpts};
use polaris_persistence::Prepared;

use super::{Additions, Cloth, additions};
use crate::store::StoreError;

type Conn = Prepared<PooledConn>;

/// All the clothing there is, once what only the furniture says of it is written into the list.
pub(crate) fn all(conn: &mut Conn) -> Result<Vec<Cloth>, StoreError> {
    let furniture: Vec<(String, String)> = conn.exec("SELECT item_name, customparams FROM items_base WHERE interaction_type = 'clothing' ORDER BY id", ())?;
    list(conn, &furniture)?;

    let rows: Vec<(i32, String, String)> = conn.exec(
        "SELECT id, name, setid FROM catalog_clothing ORDER BY id",
        (),
    )?;
    let cloth = |(id, name, sets): (i32, String, String)| {
        let sets = sets.split(',').filter_map(|set| set.parse().ok()).collect();
        Cloth { id, name, sets }
    };
    Ok(rows.into_iter().map(cloth).collect())
}

/// Writes clothing into the list that is not in it, or has no sets there. How much that is.
pub(crate) fn list(conn: &mut Conn, furniture: &[(String, String)]) -> Result<usize, StoreError> {
    let listed: Vec<(String, String)> =
        conn.exec("SELECT name, setid FROM catalog_clothing ORDER BY id", ())?;
    let Additions { missing, empty } = additions(furniture, &listed);
    let (added, filled) = (missing.len(), empty.len());
    if added > 0 || filled > 0 {
        conn.exec_batch(
            "INSERT INTO catalog_clothing (name, setid) VALUES (?, ?)",
            missing,
        )?;
        conn.exec_batch(
            "UPDATE catalog_clothing SET setid = ? WHERE name = ?",
            empty.into_iter().map(|(name, sets)| (sets, name)),
        )?;
        tracing::info!(
            added,
            filled,
            "clothing is listed that the furniture knows of"
        );
    }
    Ok(added.saturating_add(filled))
}

/// Which of it somebody has.
pub(crate) fn of(conn: &mut Conn, user: i32) -> Result<Vec<i32>, StoreError> {
    Ok(conn.exec(
        "SELECT clothing_id FROM users_clothing WHERE user_id = ? ORDER BY clothing_id",
        (user,),
    )?)
}

/// Somebody has this clothing from now on, and what it was in is gone. Whether that was there and theirs; it is not
/// done otherwise.
pub(crate) fn redeem(
    conn: &mut Conn,
    user: i32,
    cloth: i32,
    item: i32,
) -> Result<bool, StoreError> {
    let mut work = conn.transaction(TxOpts::default())?;
    let gone = work
        .exec_iter(
            "DELETE FROM items WHERE id = ? AND user_id = ?",
            (item, user),
        )?
        .affected_rows();
    if gone != 1 {
        work.rollback()?;
        return Ok(false);
    }
    work.exec_drop(
        "INSERT INTO users_clothing (user_id, clothing_id) VALUES (?, ?)",
        (user, cloth),
    )?;
    work.commit()?;
    Ok(true)
}
