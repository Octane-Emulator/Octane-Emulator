//! Where the settings of it are kept.

use std::collections::HashMap;

use super::records::WebsiteRecords;
use crate::store::{MySqlStore, StoreError};

impl WebsiteRecords for MySqlStore {
    fn website_settings(&self) -> Result<HashMap<String, String>, StoreError> {
        let mut conn = self.conn()?;
        let rows: Vec<(String, Option<String>)> =
            conn.exec("SELECT `key`, `value` FROM emulator_api", ())?;
        let set = rows
            .into_iter()
            .filter_map(|(key, value)| Some((key, value?)));
        Ok(set.collect())
    }
}
