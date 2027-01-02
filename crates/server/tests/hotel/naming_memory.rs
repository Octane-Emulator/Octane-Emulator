//! Names, as they are kept without a database.

use octane_server::naming::KeptName;
use octane_server::naming::records::NamingRecords;
use octane_server::purse::{Booked, Booking, Currency, Verdict};
use octane_server::store::{Store as _, StoreError};

use crate::memory::Memory;

impl NamingRecords for Memory {
    fn is_called(&self, name: &str, asks: i32) -> Result<bool, StoreError> {
        let tables = self.tables()?;
        let mut kept = tables.kept_names.iter().filter(|(user, _)| *user != asks);
        Ok(tables
            .called
            .iter()
            .any(|(_, known)| known.eq_ignore_ascii_case(name))
            || kept.any(|(_, kept)| kept.name.eq_ignore_ascii_case(name)))
    }

    fn take_name(
        &self,
        user: i32,
        old: &str,
        new: &str,
        now: i64,
        keeps: bool,
    ) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        if keeps {
            let id = i32::try_from(tables.kept_names.len()).unwrap() + 1;
            let name = old.to_owned();
            tables.kept_names.push((user, KeptName { id, name }));
        }
        tables.called.retain(|(who, _)| *who != user);
        tables.called.push((user, new.to_owned()));
        tables.namings.insert(user, now);
        Ok(true)
    }

    fn kept_names(&self, user: i32) -> Result<Vec<KeptName>, StoreError> {
        let tables = self.tables()?;
        let theirs = tables.kept_names.iter().filter(|(who, _)| *who == user);
        Ok(theirs.map(|(_, kept)| kept.clone()).collect())
    }

    fn let_go_of_name(&self, user: i32, id: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        tables
            .kept_names
            .retain(|(who, kept)| *who != user || kept.id != id);
        Ok(())
    }

    fn last_naming(&self, user: i32) -> Result<i64, StoreError> {
        Ok(self.tables()?.namings.get(&user).copied().unwrap_or(0))
    }

    fn buy_naming(&self, user: i32, price: i32) -> Result<Option<Option<Booked>>, StoreError> {
        if price == 0 {
            return Ok(Some(None));
        }
        let booking = Booking::grant(user, Currency::CREDITS, -price, "economy.api.credits");
        Ok(match self.book(&[booking])? {
            Verdict::Done(lines) => Some(lines.into_iter().next()),
            Verdict::Refused(_) => None,
        })
    }
}
