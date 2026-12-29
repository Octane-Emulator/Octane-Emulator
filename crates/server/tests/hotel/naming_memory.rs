//! Names, as they are kept without a database.

use polaris_server::naming::records::NamingRecords;
use polaris_server::purse::{Booked, Booking, Currency, Verdict};
use polaris_server::store::{Store as _, StoreError};

use crate::memory::Memory;

impl NamingRecords for Memory {
    fn is_called(&self, name: &str) -> Result<bool, StoreError> {
        Ok(self
            .tables()?
            .called
            .iter()
            .any(|(_, known)| known.eq_ignore_ascii_case(name)))
    }

    fn take_name(&self, user: i32, _old: &str, new: &str, now: i64) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        tables.called.retain(|(who, _)| *who != user);
        tables.called.push((user, new.to_owned()));
        tables.namings.insert(user, now);
        Ok(true)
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
