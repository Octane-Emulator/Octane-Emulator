//! What a website may ask, as it is kept without a database.

use std::collections::HashMap;

use octane_server::store::StoreError;
use octane_server::website::records::WebsiteRecords;

use crate::memory::Memory;

impl WebsiteRecords for Memory {
    fn website_settings(&self) -> Result<HashMap<String, String>, StoreError> {
        Ok(self.tables()?.website.clone())
    }
}
