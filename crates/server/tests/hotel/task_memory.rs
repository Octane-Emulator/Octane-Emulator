//! The tasks of the day and the tracks, without a database.

use std::collections::BTreeMap;

use polaris_server::pet::Fauna;
use polaris_server::prize::Present;
use polaris_server::prize::owed::{Owed, OwedRecords};
use polaris_server::purse::{Currency, Verdict};
use polaris_server::shop::{Good, Order, Receipt, Way};
use polaris_server::store::StoreError;
use polaris_server::task::{Effort, Task};

use crate::memory::{Memory, Tables};

/// The tasks there are, and how far people are with them.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    pub(crate) all: Vec<Task>,
    /// By the numbers of the users and of the tasks. It is only what was written down since they came.
    pub(crate) efforts: BTreeMap<(i32, i32), Effort>,
}

impl OwedRecords for Memory {
    fn owed(&self, user: i32) -> Result<Vec<Owed>, StoreError> {
        let tables = self.tables()?;
        let theirs = tables.unpaid.iter().filter(|(whose, _, _)| *whose == user);
        Ok(theirs.map(|(_, owed, _)| owed.clone()).collect())
    }

    fn settle_owed(
        &self,
        name: &str,
        present: Option<&Present>,
        _fauna: &Fauna,
        _now: i64,
    ) -> Result<Option<Receipt>, StoreError> {
        let mut tables = self.tables()?;
        let given = present.and_then(|present| tables.give(present));
        if given.is_some() {
            tables.unpaid.retain(|(_, owed, _)| owed.name != name);
        } else {
            let owed = tables
                .unpaid
                .iter_mut()
                .find(|(_, owed, _)| owed.name == name);
            owed.unwrap().2 += 1;
        }
        Ok(given)
    }
}

impl Tables {
    /// Gives somebody a present, or has it wait for them.
    pub(crate) fn hand_out(&mut self, present: &Present) -> Option<Receipt> {
        let given = self.give(present);
        if given.is_none()
            && let Some(owed) = &present.owed
        {
            self.unpaid.push((present.user, owed.clone(), 0));
            return Some(Receipt::default());
        }
        given
    }

    /// Gives somebody a present, unless they cannot be paid.
    pub(crate) fn give(&mut self, present: &Present) -> Option<Receipt> {
        if present.is_missing() {
            return None;
        }
        let mut receipt = Receipt::default();
        if let Some(pay) = &present.pay {
            let verdict = self.book_money(std::slice::from_ref(pay));
            let Verdict::Done(lines) = verdict else {
                return None;
            };
            receipt.paid = vec![(pay.currency, pay.amount, lines[0])];
        }
        let order = Order {
            user: present.user,
            offer: 0,
            name: String::new(),
            amount: 1,
            way: Way::Mixed,
            goods: Vec::new(),
            is_single: false,
            credits: 0,
            points: 0,
            currency: Currency::CREDITS,
            is_spared: (false, false),
            is_free: true,
            edition: None,
            daily: None,
            rented_until: None,
            bubble: 0,
            unlocks: Vec::new(),
            now: 0,
        };
        for good in &present.goods {
            let has_it = matches!(good, Good::Badge(code)
                if self.badges.contains(&(present.user, code.clone())));
            if !has_it {
                self.hand_over(&order, good, &mut receipt);
            }
        }
        Some(receipt)
    }
}
