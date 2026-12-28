//! What respect asks for as it is kept without a database.

use polaris_server::purse::{Booked, Booking};
use polaris_server::respect::records::RespectRecords;
use polaris_server::respect::{Allowance, Refilled, Replenished};
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl RespectRecords for Memory {
    fn refill(&self, daily: Allowance, every: i64, now: i64) -> Result<Refilled, StoreError> {
        let mut tables = self.tables()?;
        // Unless a test wants it to be another day, it is not.
        let last = tables.refilled.unwrap_or(now);
        if now - last <= every {
            return Ok(Refilled {
                at: last,
                is_new: false,
            });
        }
        tables.refilled = Some(now);
        for account in tables.tickets.values_mut() {
            account.respect.for_people = daily.for_people;
            account.respect.for_pets = daily.for_pets;
            account.respect.replenishes_left = daily.replenishes;
        }
        Ok(Refilled {
            at: now,
            is_new: true,
        })
    }

    fn replenish(
        &self,
        user: i32,
        to: i32,
        price: Option<&Booking>,
    ) -> Result<Option<Replenished>, StoreError> {
        let price = price.map_or(0, |price| -price.amount);
        let entry = format!("{user} has {to} respects again for {price}");
        self.tables()?.book.push(entry);
        let paid = (price > 0).then(|| Booked {
            after: 100 - price,
            line: 1,
        });
        Ok(Some(paid))
    }

    fn own_tags(&self, user: i32) -> Result<Option<String>, StoreError> {
        Ok(Some(format!("number {user};;fun;")))
    }
}
