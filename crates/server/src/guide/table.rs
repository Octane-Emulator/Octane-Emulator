//! The same in the database.

use super::Past;
use super::records::GuideRecords;
use crate::store::{MySqlStore, StoreError};

impl GuideRecords for MySqlStore {
    fn remember_guiding(&self, past: &Past) -> Result<(), StoreError> {
        let recommends = match past.recommends {
            None => "unknown",
            Some(true) => "yes",
            Some(false) => "no",
        };
        self.conn()?.exec_drop(
            "INSERT INTO guide_tours (helper_id, noob_id, help_request, recommended, started_at, ended_at, messages) \
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            (
                past.guide,
                past.newcomer,
                crate::chat::shorten(&past.text, 255),
                recommends,
                past.since,
                past.until,
                past.messages,
            ),
        )?;
        Ok(())
    }
}
