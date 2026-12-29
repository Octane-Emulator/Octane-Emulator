//! The livecam, as it is kept without a database.

use octane_server::livecam::records::LivecamRecords;
use octane_server::store::StoreError;

use crate::memory::Memory;

impl LivecamRecords for Memory {
    fn filmed_rooms(&self) -> Result<Vec<i32>, StoreError> {
        Ok(self.tables()?.filmed.clone())
    }
}
