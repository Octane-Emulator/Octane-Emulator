//! What a website's orders ask, without a database.

use polaris_server::friend::Asker;
use polaris_server::rcon::order::{Respects, Update};
use polaris_server::rcon::records::RconRecords;
use polaris_server::sample;
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl Memory {
    /// Notes this down. Says whether there is such a user.
    fn order(&self, user: i32, what: &str) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        tables.book.push(format!("{user} {what}"));
        Ok(tables.ranks_of.contains_key(&user))
    }
}

impl RconRecords for Memory {
    fn set_motto(&self, user: i32, motto: &str) -> Result<(), StoreError> {
        self.order(user, &format!("says {motto}")).map(drop)
    }

    fn mute_until(&self, user: i32, until: i64) -> Result<bool, StoreError> {
        self.order(user, &format!("absent until {until}"))
    }

    fn allow_naming(&self, user: i32, is_allowed: bool) -> Result<bool, StoreError> {
        self.order(user, &format!("may be renamed: {is_allowed}"))
    }

    fn ask_to_befriend(&self, asker: i32, user: i32) -> Result<Option<Asker>, StoreError> {
        let line = format!("{asker} asks {user}");
        let mut tables = self.tables()?;
        if tables.book.contains(&line) {
            return Ok(None);
        }
        tables.book.push(line);
        let who = sample::account(asker);
        Ok(Some(Asker {
            id: asker,
            name: who.name,
            figure: who.figure,
        }))
    }

    fn add_respects(&self, user: i32, by: Respects) -> Result<bool, StoreError> {
        self.order(
            user,
            &format!("respects {} {} {}", by.given, by.received, by.left),
        )
    }

    fn update_user(&self, user: i32, to: &Update) -> Result<bool, StoreError> {
        self.order(user, &format!("changes {} {:?}", to.score, to.figure))
    }
}
