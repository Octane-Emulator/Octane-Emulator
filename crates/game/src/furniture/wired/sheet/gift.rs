//! What is on the forms of boxes that give people something, or that ask what they have.

use super::Sheet;
use crate::furniture::wired::gift::{Boon, Gift, Raffle, Stock, Wealth};
use crate::furniture::wired::source::UserSource;

impl Sheet {
    pub(super) fn of_gift(gift: &Gift) -> Self {
        let sheet = match &gift.what {
            Boon::Badge(code) | Boon::BadgeLost(code) => Self::written(code),
            Boon::Points { of, amount } => Self::default().and(&[*of, *amount]),
            Boon::Credits(amount)
            | Boon::Duckets(amount)
            | Boon::Diamonds(amount)
            | Boon::Respect(amount)
            | Boon::Score(amount)
            | Boon::Fame(amount)
            | Boon::Rare(amount) => Self::written(&amount.to_string()),
        };
        sheet.about(gift.users)
    }

    pub(super) fn of_raffle(raffle: &Raffle) -> Self {
        let lines = raffle.prizes.iter().map(|prize| prize.line() + ";");
        let sheet = Self::written(&lines.collect::<String>());
        // The place for how much furniture can be picked says how many there are.
        let prizes = i32::try_from(raffle.prizes.len()).ok();
        Self {
            most_picks: prizes,
            ..sheet
        }
        .about(raffle.users)
        .and(&[
            raffle.spacing,
            raffle.is_each_once.into(),
            raffle.limit,
            raffle.every,
        ])
    }

    pub(super) fn of_wealth(has: &Wealth, users: UserSource) -> Self {
        match has {
            Wealth::Badge { code, .. } => Self::written(code).about(users),
            Wealth::Fund {
                order,
                amount,
                team,
                ..
            } => Self::default().about(users).and(&[
                (*team).into(),
                order.on_the_wire(),
                *amount,
                users.number(),
            ]),
        }
    }

    pub(super) fn of_stock(stock: &Stock) -> Self {
        Self::with(&stock.picks)
            .for_all(stock.quantifier)
            .and(&[stock.picks.source.number()])
    }
}
