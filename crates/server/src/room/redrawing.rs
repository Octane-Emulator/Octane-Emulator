//! A new floor plan for a room, in the database.

use mysql::{TxOpts, params};
use polaris_game::Redrawing;

use crate::store::{MySqlStore, StoreError};

/// What drawing a floor plan asks of the database.
pub trait PlanRecords {
    /// Writes down that a room has this floor plan of its own.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it, and the room keeps the one it has.
    fn redraw(&self, room: i32, plan: &Redrawing) -> Result<(), StoreError>;
}

impl PlanRecords for MySqlStore {
    fn redraw(&self, room: i32, plan: &Redrawing) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut change = conn.transaction(TxOpts::default())?;
        change.exec_drop(
            "INSERT INTO room_models_custom (id, name, door_x, door_y, door_dir, heightmap) \
             VALUES (:room, :name, :x, :y, :direction, :map) ON DUPLICATE KEY UPDATE \
                 door_x = VALUES(door_x), door_y = VALUES(door_y), \
                 door_dir = VALUES(door_dir), heightmap = VALUES(heightmap)",
            params! {
                "room" => room,
                "name" => format!("custom_{room}"),
                "x" => plan.door.0,
                "y" => plan.door.1,
                "direction" => plan.direction,
                "map" => &plan.map,
            },
        )?;
        change.exec_drop(
            "UPDATE rooms SET override_model = '1', thickness_wall = ?, thickness_floor = ?, \
                 wall_height = ? WHERE id = ?",
            (plan.walls, plan.floor, plan.height, room),
        )?;
        Ok(change.commit()?)
    }
}
