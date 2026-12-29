//! Links and networks in the database.

use mysql::prelude::Queryable;
use mysql::{PooledConn, Row, TxOpts, params};
use polaris_game::ItemId;
use polaris_persistence::Prepared;

use super::{Endpoint, Network, Networks};
use crate::store::{Columns, StoreError};

type Conn = Prepared<PooledConn>;

/// All the networks and Links of somebody. Whoever owns the room a Link is in or was given rights there is trusted with
/// it, and others who may do something there are not.
pub(crate) fn of<C: Queryable>(conn: &mut Prepared<C>, user: i32) -> Result<Networks, StoreError> {
    let all: Vec<Row> = conn.exec(
        "SELECT id, name FROM wired_link_networks WHERE owner_id = ? ORDER BY id",
        (user,),
    )?;
    let all = all.into_iter().map(|row| {
        let mut row = Columns(row);
        Ok(Network {
            id: row.get("id")?,
            name: row.get("name")?,
        })
    });
    let links: Vec<Row> = conn.exec(
        "SELECT e.item_id, e.network_id, e.room_id, e.receive_local, \
             EXISTS (SELECT 1 FROM rooms r WHERE r.id = e.room_id AND r.owner_id = e.owner_id) \
             OR EXISTS (SELECT 1 FROM room_rights g \
                 WHERE g.room_id = e.room_id AND g.user_id = e.owner_id) AS is_trusted \
         FROM wired_link_endpoints e WHERE e.owner_id = ? ORDER BY e.item_id",
        (user,),
    )?;
    let links = links.into_iter().map(|row| {
        let mut row = Columns(row);
        Ok(Endpoint {
            link: ItemId::new(row.get("item_id")?),
            network: row.get("network_id")?,
            room: row.get("room_id")?,
            hears_itself: row.flag("receive_local")?,
            is_trusted: row.flag("is_trusted")?,
        })
    });
    Ok(Networks {
        all: all.collect::<Result<_, StoreError>>()?,
        links: links.collect::<Result<_, StoreError>>()?,
    })
}

/// Writes down a new network of somebody, and gives back its number.
pub(crate) fn found(conn: &mut Conn, user: i32, name: &str) -> Result<i32, StoreError> {
    let founded = conn.exec_iter(
        "INSERT INTO wired_link_networks (owner_id, name, created_at) \
         VALUES (?, ?, UNIX_TIMESTAMP())",
        (user, name),
    )?;
    let id = founded.last_insert_id();
    id.and_then(|id| i32::try_from(id).ok())
        .ok_or_else(|| StoreError::Column {
            column: "id",
            problem: format!("a new network has {id:?} for a number"),
        })
}

/// Writes down what a network is called.
pub(crate) fn rename(conn: &mut Conn, network: i32, name: &str) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "UPDATE wired_link_networks SET name = ? WHERE id = ?",
        (name, network),
    )?)
}

/// Is rid of a network. The Links on it stay as they are set otherwise.
pub(crate) fn dissolve(conn: &mut Conn, network: i32) -> Result<(), StoreError> {
    let mut all = conn.transaction(TxOpts::default())?;
    all.exec_drop(
        "UPDATE wired_link_endpoints SET network_id = NULL WHERE network_id = ?",
        (network,),
    )?;
    all.exec_drop("DELETE FROM wired_link_networks WHERE id = ?", (network,))?;
    Ok(all.commit()?)
}

/// Writes down how a Link is set, and gives back what somebody has then. If that cannot be read, nothing is written.
pub(crate) fn connect(conn: &mut Conn, user: i32, set: &Endpoint) -> Result<Networks, StoreError> {
    let mut all = conn.transaction(TxOpts::default())?;
    all.exec_drop(
        "INSERT INTO wired_link_endpoints (item_id, network_id, room_id, owner_id, receive_local) \
         VALUES (:link, :network, :room, :owner, :hears_itself) \
         ON DUPLICATE KEY UPDATE network_id = VALUES(network_id), room_id = VALUES(room_id), \
             owner_id = VALUES(owner_id), receive_local = VALUES(receive_local)",
        params! {
            "link" => set.link.get(),
            "network" => set.network,
            "room" => set.room,
            "owner" => user,
            "hears_itself" => set.hears_itself,
        },
    )?;
    let networks = of(&mut all, user)?;
    all.commit()?;
    Ok(networks)
}

/// Forgets how a Link was set, which has been taken out of its room.
pub(crate) fn forget<C: Queryable>(conn: &mut Prepared<C>, link: ItemId) -> Result<(), StoreError> {
    Ok(conn.exec_drop(
        "DELETE FROM wired_link_endpoints WHERE item_id = ?",
        (link.get(),),
    )?)
}

/// What a room is called, if there is such a room.
pub(crate) fn room_name(conn: &mut Conn, room: i32) -> Result<Option<String>, StoreError> {
    Ok(conn
        .exec_first("SELECT name FROM rooms WHERE id = ?", (room,))?
        .flatten())
}
