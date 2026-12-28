//! The forms of contracts, of the effects that have people deal by them, and of the triggers that wait for that.

use super::{Fault, Reading};
use crate::furniture::wired::chest::ChestFault;
use crate::furniture::wired::contract::{
    Clause, Contract, ContractKind, Dealing, Element, Good, MOST_CLAUSES, MOST_PRICES, Repeats,
    Rescission, Times,
};
use crate::furniture::wired::kind::{BoxKind, EffectKind, ExtraKind};
use crate::furniture::wired::setup::{Deed, Extra, Setup, Trigger};
use crate::furniture::wired::source::{FurniSource, Picks, UserSource};
use crate::furniture::wired::variable::{Holder, Operand, Subject, Variable};
use crate::furniture::{ItemId, Nature};

/// What comes first where there are several ways to pay on a form.
const HAS_PRICES: i32 = -1;

/// How many numbers there are on the form of a bespoke contract, and how many on either side of it.
const BESPOKE_NUMBERS: usize = 10;
const SIDE: usize = 5;

/// The numbers of a form one after the other, as long as there are any.
struct Numbers<'a>(std::slice::Iter<'a, i32>);

impl Numbers<'_> {
    fn next(&mut self) -> Option<i32> {
        self.0.next().copied()
    }

    /// How many there are of something, or as many as there can be.
    fn count(&mut self, most: usize) -> Option<usize> {
        let count = self.next()?;
        Some(usize::try_from(count).unwrap_or(0).min(most))
    }

    /// Adds several things that somebody gives or gets. Nothing says that it ends in the middle of them.
    fn clauses(&mut self, clauses: &mut Vec<Clause>) -> Option<()> {
        for _ in 0..self.count(MOST_CLAUSES)? {
            let [kind, currency, is_wall, article, amount] = [
                self.next()?,
                self.next()?,
                self.next()?,
                self.next()?,
                self.next()?,
            ];
            let what = if kind == 1 {
                Good::Furniture {
                    is_wall: is_wall == 1,
                    article,
                    poster: String::new(),
                }
            } else {
                Good::Money(currency)
            };
            clauses.extend((amount > 0).then_some(Clause { what, amount }));
        }
        Some(())
    }

    /// Every way to pay, and what is given for it. Where it ends too early the way to pay that it ends in is none.
    fn rules(&mut self) -> (Vec<Vec<Clause>>, Vec<Clause>) {
        let mut prices = Vec::new();
        for _ in 0..self.count(MOST_PRICES).unwrap_or_default() {
            let mut price = Vec::new();
            if self.clauses(&mut price).is_none() {
                return (prices, Vec::new());
            }
            prices.push(price);
        }
        let mut returns = Vec::new();
        // As much of it as there is.
        let _ = self.clauses(&mut returns);
        (prices, returns)
    }

    /// The same from the oldest clients, which knew only money and one way to pay.
    fn old_rules(&mut self, count: i32) -> (Vec<Vec<Clause>>, Vec<Clause>) {
        let (mut price, mut returns) = (Vec::new(), Vec::new());
        for _ in 0..usize::try_from(count).unwrap_or(0).min(MOST_CLAUSES) {
            let (Some(way), Some(currency), Some(amount)) = (self.next(), self.next(), self.next())
            else {
                break;
            };
            if amount > 0 {
                let side = if way == 1 { &mut returns } else { &mut price };
                side.push(Clause {
                    what: Good::Money(currency),
                    amount,
                });
            }
        }
        (vec![price], returns)
    }
}

impl Reading<'_> {
    /// What a contract says.
    pub(super) fn contract(&self, kind: ContractKind, before: &Setup) -> Result<Contract, Fault> {
        let mut contract = match before {
            Setup::Extra(Extra::Contract(before)) => (**before).clone(),
            _ => Contract::fresh(kind),
        };
        if kind == ContractKind::Bespoke && self.is_bespoke() {
            contract.bespoke = Some(Box::new([self.side(false)?, self.side(true)?]));
            contract.prices = vec![Vec::new()];
            contract.returns.clear();
            return Ok(contract);
        }
        let mut numbers = Numbers(self.form.numbers.iter());
        (contract.prices, contract.returns) = match numbers.next() {
            Some(HAS_PRICES) if self.form.numbers.len() > 1 => numbers.rules(),
            Some(count) if count != HAS_PRICES => numbers.old_rules(count),
            _ => (Vec::new(), Vec::new()),
        };
        if contract.prices.is_empty() {
            contract.prices.push(Vec::new());
        }
        contract.bespoke = None;
        for (index, poster) in posters(&self.form.text) {
            if let Some(clause) = contract.clauses_mut().nth(index)
                && let Good::Furniture { poster: of, .. } = &mut clause.what
            {
                poster.clone_into(of);
            }
        }
        contract.chests = self.present(&self.picks);
        Ok(contract)
    }

    /// Whether it is the form that bespoke contracts have now, and not the one all others have.
    fn is_bespoke(&self) -> bool {
        let is_choice = |number: Option<i32>| matches!(number, Some(0 | 1));
        self.form.numbers.len() == BESPOKE_NUMBERS
            && is_choice(self.number(0))
            && is_choice(self.number(SIDE))
    }

    fn side(&self, is_reward: bool) -> Result<Element, Fault> {
        let place = usize::from(is_reward);
        let first = if is_reward { SIDE } else { 0 };
        let at = |index: usize| self.number(first + index);
        let is_on = at(0) == Some(1);
        let wants_variable = at(2) == Some(1);
        let variable = self.form.variables.get(place);
        let variable = variable.and_then(|name| Variable::sent(name));
        let variable =
            variable.filter(|variable| wants_variable && matches!(variable, Variable::Made(_)));
        if is_on && wants_variable && variable.is_none() {
            return Err(Fault::NoVariable);
        }
        let picks = if is_reward {
            &self.second_picks
        } else {
            &self.picks
        };
        let users = self.form.user_sources.get(place).copied();
        Ok(Element {
            is_on,
            is_furniture: at(1) == Some(1),
            amount: Operand {
                is_variable: variable.is_some(),
                number: Element::number(at(3).unwrap_or(1)),
                what: Subject {
                    variable,
                    holder: at(4).map_or(Holder::Room, Holder::rewarded),
                    furni: Picks {
                        source: self.furni_source(place + 2),
                        items: Vec::new(),
                    },
                    users: users
                        .and_then(UserSource::of)
                        .unwrap_or(UserSource::Selector),
                    cell: None,
                },
                ..Operand::default()
            },
            models: Picks {
                source: self.furni_source(place),
                items: self.present(picks),
            },
        })
    }

    fn is_contract(&self, id: ItemId) -> bool {
        matches!(
            self.box_kind(id),
            Some(BoxKind::Extra(ExtraKind::Contract(_)))
        )
    }

    fn box_kind(&self, id: ItemId) -> Option<BoxKind> {
        match self.item(id)?.definition.kind.nature {
            Nature::Wired(kind) => kind,
            _ => None,
        }
    }

    /// What an effect does that has to do with contracts.
    pub(super) fn deed_of_contract(&self, kind: EffectKind) -> Result<Deed, Fault> {
        Ok(if kind == EffectKind::Deal {
            Deed::Deal(Box::new(self.dealing()?))
        } else {
            Deed::Rescind(self.rescission()?)
        })
    }

    /// How people are to deal by a contract.
    fn dealing(&self) -> Result<Dealing, Fault> {
        let is_picked = |source| matches!(source, FurniSource::Picked | FurniSource::SecondPicks);
        let (chests, contracts) = (self.furni_source(0), self.furni_source(1));
        let answers_wired = |id: ItemId| {
            let chest = self.item(id).and_then(|item| item.chest.as_ref());
            chest.is_some_and(|chest| chest.answers_wired())
        };
        let has_any = self.present(&self.picks);
        if is_picked(chests)
            && (has_any.is_empty() || self.picked_other(&self.picks, answers_wired))
        {
            return Err(Fault::Chest(ChestFault::NoChest));
        }
        if is_picked(contracts) && self.picked_other(&self.second_picks, |id| self.is_contract(id))
        {
            return Err(Fault::Chest(ChestFault::NoContract));
        }
        let variable = self.made_variable().filter(|_| self.is_ticked(2));
        Ok(Dealing {
            chests: Picks {
                source: chests,
                items: has_any,
            },
            contracts: Picks {
                source: contracts,
                items: self.present(&self.second_picks),
            },
            repeats: Repeats::of(self.number(0).unwrap_or_default()),
            times: Operand {
                is_variable: variable.is_some(),
                number: Times::number_of(self.number(1).unwrap_or(1)),
                what: Subject {
                    variable: variable.map(Variable::Made),
                    holder: self.number(3).map_or(Holder::Room, Holder::rewarded),
                    furni: Picks {
                        source: self.furni_source(2),
                        items: Vec::new(),
                    },
                    users: self.users_of(1),
                    cell: None,
                },
                ..Operand::default()
            },
            is_timed: self.is_ticked(4),
            seconds: Dealing::seconds(self.number(5)),
            users: self.users_of(0),
        })
    }

    /// How whoever set an effect off is to stop dealing.
    fn rescission(&self) -> Result<Rescission, Fault> {
        if self.picked_other(&self.picks, |id| self.is_contract(id)) {
            return Err(Fault::Chest(ChestFault::NoContract));
        }
        Ok(Rescission {
            contracts: Picks {
                source: self.furni_source(0),
                items: self.present(&self.picks),
            },
            is_any: self.is_ticked(0),
            is_old: false,
        })
    }

    /// The contracts and effects that a trigger waits for.
    pub(super) fn dealt(&self, has_failed: bool) -> Result<Trigger, Fault> {
        let is_deal = |id: ItemId| {
            self.is_contract(id)
                || matches!(
                    self.box_kind(id),
                    Some(BoxKind::Effect(
                        EffectKind::Deal | EffectKind::Rescind | EffectKind::Pay(_)
                    ))
                )
        };
        if self.picked_other(&self.picks, is_deal) {
            return Err(Fault::Chest(ChestFault::NoDeal));
        }
        let mut by = Vec::new();
        for &id in &self.picks {
            if id.get() > 0 && !by.contains(&id) {
                by.push(id);
            }
        }
        Ok(Trigger::Dealt { by, has_failed })
    }
}

/// Which posters are meant, by the place of each among everything a contract says.
fn posters(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.split(',').filter_map(|pair| {
        let (index, poster) = pair.split_once('=')?;
        Some((index.trim().parse().ok()?, poster))
    })
}
