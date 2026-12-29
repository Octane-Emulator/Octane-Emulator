//! The livecam, as it is kept without a database.

use polaris_server::livecam::records::LivecamRecords;
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl LivecamRecords for Memory {
    fn filmed_rooms(&self) -> Result<Vec<i32>, StoreError> {
        Ok(self.tables()?.filmed.clone())
    }
}
