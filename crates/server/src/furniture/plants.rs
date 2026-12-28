//! Plants in the tables `item_plants` and `item_plants_data`.

use std::collections::HashMap;

use mysql::PooledConn;
use polaris_game::{ItemId, Plant};
use polaris_persistence::Prepared;

use crate::store::StoreError;

type Conn = Prepared<PooledConn>;

/// How often each sort of plant grows and the state it has once it is dead, by its name in small letters.
pub(super) fn sorts(conn: &mut Conn) -> Result<HashMap<String, (i32, i32)>, StoreError> {
    let rows: Vec<(String, i32, i32)> = conn.exec(
        "SELECT item_name, grow_counts, death_count FROM item_plants",
        (),
    )?;
    let sort = |(name, grows, dead): (String, _, _)| (name.to_lowercase(), (grows, dead));
    Ok(rows.into_iter().map(sort).collect())
}

/// How far the plants in a room are, as far as that is known.
pub(crate) fn in_room(conn: &mut Conn, room: i32) -> Result<HashMap<ItemId, Plant>, StoreError> {
    let rows: Vec<(i32, i32, i64, i32)> = conn.exec(
        "SELECT p.item_id, p.count_state, p.last_water_date, p.state \
         FROM item_plants_data p INNER JOIN items i ON i.id = p.item_id WHERE i.room_id = ?",
        (room,),
    )?;
    let plant = |(id, grown, watered_at, state)| {
        let plant = Plant {
            grown,
            watered_at,
            is_dead: state != 0,
        };
        (ItemId::new(id), plant)
    };
    Ok(rows.into_iter().map(plant).collect())
}

/// Notes how far a plant is, or forgets about it.
pub(crate) fn keep(conn: &mut Conn, id: ItemId, plant: Option<Plant>) -> Result<(), StoreError> {
    let Some(plant) = plant else {
        let forget = "DELETE FROM item_plants_data WHERE item_id = ?";
        return Ok(conn.exec_drop(forget, (id.get(),))?);
    };
    Ok(conn.exec_drop(
        "INSERT INTO item_plants_data (item_id, count_state, last_water_date, state) VALUES (?, ?, ?, ?) \
         ON DUPLICATE KEY UPDATE count_state = VALUES(count_state), \
             last_water_date = VALUES(last_water_date), state = VALUES(state)",
        (
            id.get(),
            plant.grown,
            plant.watered_at,
            i32::from(plant.is_dead),
        ),
    )?)
}
