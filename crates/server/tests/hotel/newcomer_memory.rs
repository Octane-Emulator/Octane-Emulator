//! People who are new, as they are kept without a database.

use std::collections::{BTreeMap, BTreeSet};

use octane_server::newcomer::records::NewcomerRecords;
use octane_server::newcomer::{StarterGift, Tour};
use octane_server::store::StoreError;

use crate::memory::Memory;

/// What is kept of them.
#[derive(Debug, Default)]
pub(crate) struct Newcomers {
    /// The gifts there are.
    pub(crate) gifts: Vec<StarterGift>,
    /// Who has had one.
    pub(crate) rewarded: BTreeSet<i32>,
    /// How far they are.
    pub(crate) tours: BTreeMap<i32, Tour>,
    /// Who has yet to say what they begin with.
    pub(crate) waiting: BTreeSet<i32>,
    /// Where their mail goes.
    pub(crate) addresses: BTreeMap<i32, String>,
}

impl NewcomerRecords for Memory {
    fn starter_gifts(&self) -> Result<Vec<StarterGift>, StoreError> {
        Ok(self.tables()?.newcomers.gifts.clone())
    }

    fn claim_starter_gift(&self, user: i32) -> Result<bool, StoreError> {
        Ok(self.tables()?.newcomers.rewarded.insert(user))
    }

    fn return_starter_gift(&self, user: i32) -> Result<(), StoreError> {
        self.tables()?.newcomers.rewarded.remove(&user);
        Ok(())
    }

    fn toured(&self, user: i32, tour: Tour) -> Result<(), StoreError> {
        self.tables()?.newcomers.tours.insert(user, tour);
        Ok(())
    }

    fn has_yet_to_begin(&self, user: i32, is_new: bool) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        if is_new {
            tables.newcomers.waiting.insert(user);
        }
        Ok(tables.newcomers.waiting.contains(&user))
    }

    fn begin(&self, user: i32, _name: &str, template: i32) -> Result<Option<i32>, StoreError> {
        let was_waiting = self.tables()?.newcomers.waiting.remove(&user);
        Ok((was_waiting && template > 0).then_some(2))
    }

    fn address_of(&self, user: i32) -> Result<(String, bool), StoreError> {
        let address = self.tables()?.newcomers.addresses.get(&user).cloned();
        Ok((address.unwrap_or_default(), false))
    }

    fn take_address(&self, user: i32, address: &str) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let mut others = tables.newcomers.addresses.iter();
        if others.any(|(who, known)| *who != user && known == address) {
            return Ok(false);
        }
        tables.newcomers.addresses.insert(user, address.to_owned());
        Ok(true)
    }
}
