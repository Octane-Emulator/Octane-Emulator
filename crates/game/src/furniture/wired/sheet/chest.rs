//! What is on the forms of boxes that give people something out of chests, or that go by what is in them.

use super::Sheet;
use crate::furniture::wired::chest::{Payout, Stocktaking, Stored};
use crate::furniture::wired::variable::{Holder, Subject, Variable};

impl Sheet {
    pub(super) fn of_payout(payout: &Payout) -> Self {
        let by = &payout.amount;
        let named = by.what.named().filter(|_| by.is_variable);
        Self {
            picks: payout.chests.items.clone(),
            second_picks: by.what.furni.items.clone(),
            furni_sources: vec![payout.chests.source.number(), by.what.furni.source.number()],
            user_sources: vec![payout.users.number(), by.what.users.number()],
            variables: Variable::list(&[named]),
            ..Self::written(&payout.text)
        }
        .and(&[
            payout.is_everything.into(),
            by.number,
            by.is_variable.into(),
            by.what.holder.on_the_wire(),
            payout.is_shown.into(),
            payout.what.number(),
        ])
    }

    pub(super) fn of_stored(stored: &Stored) -> Self {
        let Subject {
            furni,
            users,
            holder,
            ..
        } = &stored.amount.what;
        let chests = &stored.chests;
        let sheet = match &stored.sorts {
            Some(sorts) => Self {
                picks: sorts.picks.items.clone(),
                second_picks: chests.items.clone(),
                furni_sources: vec![
                    sorts.picks.source.number(),
                    chests.source.number(),
                    furni.source.number(),
                ],
                ..Self::default()
            },
            None => Self {
                second_picks: furni.items.clone(),
                furni_sources: vec![chests.source.number(), furni.source.number()],
                ..Self::with(chests)
            },
        };
        Self {
            variables: Variable::list(&[stored.amount.what.named()]),
            ..sheet
        }
        .about(*users)
        .for_all(stored.quantifier)
        .and(&[
            stored.amount.number,
            stored.amount.is_variable.into(),
            holder.on_the_wire(),
            stored.order.on_the_wire(),
        ])
    }

    pub(super) fn of_stocktaking(stocktaking: &Stocktaking) -> Self {
        let named = stocktaking.variable.map(Variable::Made);
        let named = named.as_ref().map(|named| (Holder::Context, named));
        Self {
            picks: stocktaking.sorts.items.clone(),
            second_picks: stocktaking.chests.items.clone(),
            furni_sources: vec![
                stocktaking.sorts.source.number(),
                stocktaking.chests.source.number(),
            ],
            variables: Variable::list(&[named]),
            ..Self::default()
        }
        .and(&[stocktaking.is_shown_only.into()])
    }
}
