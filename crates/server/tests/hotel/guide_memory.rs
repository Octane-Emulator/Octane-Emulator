//! What the hotel keeps of guides, for the tests.

use octane_server::guide::Past;
use octane_server::guide::records::GuideRecords;
use octane_server::store::StoreError;

use crate::memory::Memory;

impl GuideRecords for Memory {
    fn remember_guiding(&self, past: &Past) -> Result<(), StoreError> {
        self.tables()?.guided.push(past.clone());
        Ok(())
    }
}
