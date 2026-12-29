//! The tasks of the day and the tracks, without a database.

use std::collections::BTreeMap;

use polaris_server::prize::Present;
use polaris_server::purse::{Currency, Verdict};
use polaris_server::shop::{Good, Order, Receipt, Way};
use polaris_server::task::{Effort, Task};

use crate::memory::Tables;

/// The tasks there are, and how far people are with them.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    pub(crate) all: Vec<Task>,
    /// By the numbers of the users and of the tasks. It is only what was written down since they came.
    pub(crate) efforts: BTreeMap<(i32, i32), Effort>,
}

impl Tables {
    /// Gives somebody a present, unless they cannot be paid.
    pub(crate) fn give(&mut self, present: &Present) -> Option<Receipt> {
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
