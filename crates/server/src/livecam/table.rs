//! The livecam in the database.

use super::records::LivecamRecords;
use crate::store::{MySqlStore, StoreError};

impl LivecamRecords for MySqlStore {
    fn filmed_rooms(&self) -> Result<Vec<i32>, StoreError> {
        Ok(self.conn()?.exec(
            "SELECT room_id FROM livecam_rooms WHERE enabled = 1 AND room_id > 0 \
             ORDER BY sort_order, room_id LIMIT 100",
            (),
        )?)
    }
}
