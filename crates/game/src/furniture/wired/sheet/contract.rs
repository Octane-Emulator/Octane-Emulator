//! What is on the forms of contracts, and of the effects that have people deal by them.

use super::Sheet;
use crate::furniture::wired::contract::{Clause, Contract, Dealing, Element, Good};
use crate::furniture::wired::variable::Variable;

/// What comes first where there are several ways to pay on a form.
const HAS_PRICES: i32 = -1;

fn count(clauses: &[Clause]) -> i32 {
    i32::try_from(clauses.len()).unwrap_or(i32::MAX)
}

/// Some of what a contract says, in numbers.
fn numbers(clauses: &[Clause]) -> impl Iterator<Item = i32> {
    let clauses_in_numbers = clauses.iter().flat_map(|clause| match &clause.what {
        Good::Money(currency) => [0, *currency, 0, 0, clause.amount],
        Good::Furniture {
            is_wall, article, ..
        } => [1, 0, (*is_wall).into(), *article, clause.amount],
    });
    std::iter::once(count(clauses)).chain(clauses_in_numbers)
}

impl Sheet {
    pub(super) fn of_contract(contract: &Contract) -> Self {
        if let Some(sides) = contract.elements() {
            return Self::of_bespoke(&sides);
        }
        let posters = (0..)
            .zip(contract.clauses())
            .filter_map(|(index, clause): (usize, _)| match &clause.what {
                Good::Furniture { poster, .. } if !poster.is_empty() => {
                    Some(format!("{index}={poster}"))
                }
                _ => None,
            });
        let posters: Vec<String> = posters.collect();
        let prices = i32::try_from(contract.prices.len()).unwrap_or(i32::MAX);
        let rules = [HAS_PRICES, prices].into_iter();
        let rules = rules.chain(contract.prices.iter().flat_map(|price| numbers(price)));
        Self {
            text: posters.join(","),
            numbers: rules.chain(numbers(&contract.returns)).collect(),
            ..Self::picking(&contract.chests)
        }
    }

    fn of_bespoke(sides: &[Element; 2]) -> Self {
        let named = sides.each_ref().map(|side| {
            let named = side.amount.what.named();
            named.filter(|_| side.amount.is_variable)
        });
        let [price, reward] = sides;
        let sources = [
            &price.models,
            &reward.models,
            &price.amount.what.furni,
            &reward.amount.what.furni,
        ];
        let numbers = sides.iter().flat_map(|side| {
            [
                side.is_on.into(),
                side.is_furniture.into(),
                side.amount.is_variable.into(),
                side.amount.number,
                side.amount.what.holder.on_the_wire(),
            ]
        });
        Self {
            second_picks: reward.models.items.clone(),
            numbers: numbers.collect(),
            furni_sources: sources.map(|picks| picks.source.number()).to_vec(),
            user_sources: sides
                .iter()
                .map(|side| side.amount.what.users.number())
                .collect(),
            variables: Variable::list(&named),
            ..Self::picking(&price.models.items)
        }
    }

    pub(super) fn of_dealing(dealing: &Dealing) -> Self {
        let by = &dealing.times;
        let named = by.what.named().filter(|_| by.is_variable);
        Self {
            picks: dealing.chests.items.clone(),
            second_picks: dealing.contracts.items.clone(),
            furni_sources: vec![
                dealing.chests.source.number(),
                dealing.contracts.source.number(),
                by.what.furni.source.number(),
            ],
            user_sources: vec![dealing.users.number(), by.what.users.number()],
            variables: Variable::list(&[named]),
            ..Self::default()
        }
        .and(&[
            dealing.repeats.number(),
            by.number,
            by.is_variable.into(),
            by.what.holder.on_the_wire(),
            dealing.is_timed.into(),
            dealing.seconds,
        ])
    }
}
