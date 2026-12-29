//! What is said of people, as it is kept without a database.

use polaris_server::account::Preferences;
use polaris_server::friend::Whom;
use polaris_server::profile::records::ProfileRecords;
use polaris_server::profile::{Bond, Gallery, Portrait, Setting};
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl ProfileRecords for Memory {
    fn person_in_full(&self, whom: &Whom, _viewer: i32) -> Result<Option<Portrait>, StoreError> {
        let portraits = &self.tables()?.portraits;
        let is_them = |portrait: &&Portrait| match whom {
            Whom::User(id) => portrait.id == *id,
            Whom::Called(name) => portrait.name == *name,
        };
        Ok(portraits.iter().find(is_them).cloned())
    }

    fn bonds(&self, user: i32) -> Result<(bool, Vec<Bond>), StoreError> {
        Ok(self.tables()?.bonds.get(&user).cloned().unwrap_or_default())
    }

    fn gallery(&self) -> Result<Gallery, StoreError> {
        Ok(self.tables()?.gallery.clone())
    }

    fn keep_setting(&self, user: i32, setting: Setting) -> Result<(), StoreError> {
        self.tables()?.settings.insert(user, setting);
        Ok(())
    }

    fn block(&self, user: i32, other: i32, is_blocked: bool) -> Result<(), StoreError> {
        let blocked = &mut self.tables()?.blocked;
        blocked.retain(|&pair| pair != (user, other));
        if is_blocked {
            blocked.push((user, other));
        }
        Ok(())
    }

    fn keep_preferences(&self, user: i32, likes: &Preferences) -> Result<(), StoreError> {
        self.tables()?.tastes.insert(user, likes.clone());
        Ok(())
    }
}
