//! What a website may ask, as it is kept without a database.

use std::collections::HashMap;

use polaris_server::store::StoreError;
use polaris_server::website::records::WebsiteRecords;

use crate::memory::Memory;

impl WebsiteRecords for Memory {
    fn website_settings(&self) -> Result<HashMap<String, String>, StoreError> {
        Ok(self.tables()?.website.clone())
    }
}
