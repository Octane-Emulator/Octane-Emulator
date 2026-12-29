//! The same in the database.

use super::records::CinemaRecords;
use crate::store::{MySqlStore, StoreError};

impl CinemaRecords for MySqlStore {
    fn open_cinema(&self, room: i32, is_open: bool) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE rooms SET youtube_enabled = ? WHERE id = ?",
            (is_open, room),
        )?)
    }
}
