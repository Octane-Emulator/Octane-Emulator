//! What names are dressed up with, as it is kept without a database.

use polaris_server::finery::records::{Adornment, FineryRecords, Wearing};
use polaris_server::finery::rules::Cost;
use polaris_server::finery::{Finery, NickIcon, Offers, Prefix};
use polaris_server::purse::{Booked, Booking, Verdict};
use polaris_server::store::StoreError;

use crate::memory::Memory;

impl FineryRecords for Memory {
    fn finery(&self, user: i32) -> Result<Finery, StoreError> {
        Ok(self
            .tables()?
            .finery
            .get(&user)
            .cloned()
            .unwrap_or_default())
    }

    fn finery_offers(&self) -> Result<Offers, StoreError> {
        Ok(self.tables()?.finery_offers.clone())
    }

    fn icon_for_sale(&self, key: &str) -> Result<Option<bool>, StoreError> {
        Ok(self.tables()?.finery_offers.icon(key).map(|_| true))
    }

    fn wear_finery(&self, user: i32, what: &Wearing) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let own = tables.finery.entry(user).or_default();
        match what {
            Wearing::Prefix(id) => {
                for prefix in &mut own.prefixes {
                    prefix.is_worn = prefix.id == *id;
                }
            }
            Wearing::Icon(id) => {
                for icon in &mut own.icons {
                    icon.is_worn = icon.id == *id;
                }
            }
            Wearing::Order(order) => own.order.clone_from(order),
        }
        Ok(())
    }

    fn drop_prefix(&self, user: i32, prefix: i32) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let own = tables.finery.entry(user).or_default();
        own.prefixes.retain(|other| other.id != prefix);
        Ok(())
    }

    fn buy_finery(
        &self,
        user: i32,
        what: &Adornment,
        costs: &[Cost],
    ) -> Result<Option<(i32, Vec<Booked>)>, StoreError> {
        let mut tables = self.tables()?;
        let costs = costs.iter();
        let costs: Vec<Booking> = costs
            .map(|(currency, amount, _)| Booking::grant(user, *currency, -amount, "finery"))
            .collect();
        let Verdict::Done(lines) = tables.book_money(&costs) else {
            return Ok(None);
        };
        let own = tables.finery.entry(user).or_default();
        let id = i32::try_from(own.prefixes.len() + own.icons.len()).unwrap() + 1;
        match what {
            Adornment::Prefix(prefix) => own.prefixes.push(Prefix {
                id,
                ..prefix.clone()
            }),
            Adornment::Icon(key) => own.icons.push(NickIcon {
                id,
                key: key.clone(),
                is_worn: false,
            }),
        }
        Ok(Some((id, lines)))
    }
}
