//! The forms of boxes that give people something of the hotel's, or that ask what they have.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::gift::{
    Boon, BoonKind, Bounty, Fund, Gift, GiftFault, Raffle, Stock, Wealth,
};
use crate::furniture::wired::kind::EffectKind;
use crate::furniture::wired::setup::Check;
use crate::furniture::wired::source::{FurniSource, Picks, UserSource};

impl Reading<'_> {
    /// How much of something is typed, which has to be more than nothing.
    pub(super) fn typed_amount(&self) -> Option<i32> {
        let typed: Option<i32> = self.form.text.trim_matches(|c: char| c <= ' ').parse().ok();
        typed.filter(|&amount| amount > 0)
    }

    pub(super) fn gift(&self, kind: BoonKind, terms: &Terms<'_>) -> Result<Gift, Fault> {
        if terms.bounty == Bounty::Nothing {
            return Err(self.incomplete());
        }
        let what = match kind {
            BoonKind::Badge | BoonKind::BadgeLost => {
                let code = self.form.text.trim_matches(|c: char| c <= ' ');
                if code.is_empty() {
                    return Err(self.incomplete());
                }
                if kind == BoonKind::Badge {
                    Boon::Badge(code.to_owned())
                } else {
                    Boon::BadgeLost(code.to_owned())
                }
            }
            BoonKind::Points => {
                let [of, amount] = self.demand_numbers(EffectKind::Grant(kind), 2)?;
                if amount <= 0 {
                    return Err(Fault::Gift(GiftFault::Amount));
                }
                Boon::Points { of, amount }
            }
            _ => Boon::much(kind, self.typed_amount().ok_or_else(|| self.incomplete())?),
        };
        Ok(Gift {
            what: what.within(terms.limits.gifts),
            users: self.users(),
        })
    }

    pub(super) fn raffle(&self, terms: &Terms<'_>) -> Result<Raffle, Fault> {
        if terms.bounty != Bounty::Everything {
            return Err(self.incomplete());
        }
        let &[spacing, _, limit, every, ..] = self.form.numbers.as_slice() else {
            return Err(Fault::TooFewNumbers(EffectKind::Raffle));
        };
        Ok(Raffle {
            prizes: Raffle::typed(&self.form.text).ok_or(Fault::Gift(GiftFault::Prizes))?,
            users: self.users(),
            spacing,
            every: every.max(1),
            is_each_once: self.is_ticked(1),
            limit,
            won: 0,
        })
    }

    pub(super) fn has_badge(&self, is_worn: bool) -> Check {
        Check::Wealth {
            has: Wealth::Badge {
                code: Wealth::code(&self.form.text),
                is_worn,
            },
            users: self.users(),
            quantifier: self.quantifier(),
        }
    }

    /// Its form says by a number where the people come from.
    pub(super) fn has_fund(&self, of: Fund) -> Check {
        let team = self.number(0).map_or(1, Wealth::team);
        let order = self.number(1).unwrap_or(-1);
        let users = self.number(3).and_then(UserSource::of);
        Check::Wealth {
            has: Wealth::Fund {
                of,
                order: Wealth::order(order),
                amount: Wealth::amount(self.number(2).unwrap_or_default()),
                team,
            },
            users: users.unwrap_or_default(),
            quantifier: self.quantifier(),
        }
    }

    /// And that of this where the furniture does.
    pub(super) fn has_stock(&self) -> Check {
        let source = self.number(0).and_then(FurniSource::of);
        let picks = match self.furni_from(source.unwrap_or_default()) {
            Picks {
                source: FurniSource::SecondPicks,
                ..
            } => Picks::default(),
            picks => picks,
        };
        Check::Stock(Stock {
            picks,
            quantifier: self.quantifier(),
        })
    }
}
