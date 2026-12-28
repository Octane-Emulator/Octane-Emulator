//! The forms of boxes that give people something out of chests, or that go by what is in them.

use super::{Fault, Reading, Terms};
use crate::furniture::ItemId;
use crate::furniture::chest::Keeps;
use crate::furniture::wired::chest::{ChestFault, Models, Payment, Payout, Stocktaking, Stored};
use crate::furniture::wired::gift::Wealth;
use crate::furniture::wired::setup::Check;
use crate::furniture::wired::source::{Picks, UserSource};
use crate::furniture::wired::variable::{Holder, Operand, Subject, Variable};

impl Reading<'_> {
    /// The variable that was chosen, which has to be one that a box makes.
    pub(super) fn made_variable(&self) -> Option<ItemId> {
        let named = self.form.variables.first()?;
        match Variable::sent(named)? {
            Variable::Made(id) => Some(id),
            Variable::BuiltIn(_) => None,
        }
    }

    /// The people of one of two lots.
    pub(super) fn users_of(&self, lot: usize) -> UserSource {
        let usual = self.kind.traits().people.get(lot).map(|lot| lot.usual);
        let sent = self.form.user_sources.get(lot).copied();
        let source = sent.or(usual).and_then(UserSource::of);
        source.unwrap_or_default()
    }

    /// Whether something that was picked is something it cannot be. What is not there any more does no harm.
    pub(super) fn picked_other(
        &self,
        items: &[ItemId],
        mut is_right: impl FnMut(ItemId) -> bool,
    ) -> bool {
        let mut there = items.iter().filter(|&&id| self.item(id).is_some());
        !there.all(|&id| is_right(id))
    }

    fn keeps(&self, id: ItemId) -> Option<Keeps> {
        Some(self.item(id)?.chest.as_ref()?.size.keeps)
    }

    /// What an effect gives out of chests for this. They have to belong to whoever the box belongs to, and wired has to be
    /// let do something with them.
    pub(super) fn payout(&self, keeps: Keeps, terms: &Terms<'_>) -> Result<Payout, Fault> {
        let is_usable = |id: ItemId| {
            self.item(id).is_some_and(|item| {
                let chest = item.chest.as_ref();
                let chest = chest.filter(|chest| chest.size.keeps == keeps);
                item.owner.id == terms.owner && chest.is_some_and(|chest| chest.answers_wired())
            })
        };
        if self.picked_other(&self.picks, is_usable) {
            return Err(Fault::Chest(match keeps {
                Keeps::Coins => ChestFault::NoCoinChest,
                Keeps::Furniture => ChestFault::NoFurnitureChest,
            }));
        }
        let variable = self.made_variable().filter(|_| self.is_ticked(2));
        Ok(Payout {
            chests: Picks {
                source: self.furni_source(0),
                items: self.present(&self.picks),
            },
            what: Payment::of(keeps, self.number(5).unwrap_or_default()),
            is_everything: self.is_ticked(0),
            amount: Operand {
                is_variable: variable.is_some(),
                number: self.number(1).unwrap_or(1).max(1),
                what: Subject {
                    variable: variable.map(Variable::Made),
                    holder: self.number(3).map_or(Holder::Room, Holder::rewarded),
                    furni: Picks {
                        source: self.furni_source(1),
                        items: self.present(&self.second_picks),
                    },
                    users: self.users_of(1),
                    cell: None,
                },
                ..Operand::default()
            },
            users: self.users_of(0),
            text: self.form.praise.clone(),
            is_shown: self.is_ticked(4),
        })
    }

    /// What a condition asks of what is in chests: of everything, or only of furniture like some that was picked first.
    pub(super) fn stored(&self, is_by_sort: bool, terms: &Terms<'_>) -> Result<Check, Fault> {
        let typed = || Variable::stored(self.form.text.trim());
        let variable = match self.form.variables.first() {
            Some(name) if !name.trim().is_empty() => Variable::sent(name),
            _ => typed(),
        };
        let variable = variable.filter(|variable| matches!(variable, Variable::Made(_)));
        let is_variable = self.is_ticked(1);
        if is_variable && variable.is_none() {
            return Err(self.incomplete());
        }
        let most = terms.limits.picks;
        if self.picks.len() > most || self.second_picks.len() > most {
            return Err(self.incomplete());
        }
        let (chests, others) = if is_by_sort {
            (&self.second_picks, &self.picks)
        } else {
            (&self.picks, &self.second_picks)
        };
        if self.picked_other(chests, |id| self.keeps(id).is_some()) {
            return Err(Fault::Chest(ChestFault::NoChest));
        }
        let (chests, others) = (self.present(chests), self.present(others));
        let place = usize::from(is_by_sort);
        let sorts = is_by_sort.then(|| Models {
            picks: Picks {
                source: self.furni_source(0),
                items: others.clone(),
            },
            // Nobody types one any more.
            article: 0,
        });
        Ok(Check::Stored(Box::new(Stored {
            chests: Picks {
                source: self.furni_source(place),
                items: chests,
            },
            order: Wealth::order(self.number(3).unwrap_or(-1)),
            amount: Operand {
                is_variable,
                number: self.number(0).unwrap_or(1).max(0),
                what: Subject {
                    variable,
                    holder: self.number(2).map_or(Holder::Room, Holder::counted),
                    furni: Picks {
                        source: self.furni_source(place + 1),
                        items: if is_by_sort { Vec::new() } else { others },
                    },
                    users: self.users_of(0),
                    cell: None,
                },
                ..Operand::default()
            },
            sorts,
            quantifier: self.quantifier(),
        })))
    }

    /// What an extra counts in chests, and which variable is so much then.
    pub(super) fn stocktaking(&self, terms: &Terms<'_>) -> Result<Stocktaking, Fault> {
        let variable = self.made_variable().ok_or(Fault::NoVariable)?;
        if !terms.makes(Holder::Context, variable) {
            return Err(Fault::Variable);
        }
        let is_right = |id| self.keeps(id) == Some(Keeps::Furniture);
        if self.picked_other(&self.second_picks, is_right) {
            return Err(Fault::Chest(ChestFault::NoFurnitureChest));
        }
        let from = |lot: usize, items: &[ItemId]| Picks {
            source: self.furni_source(lot),
            items: self.present(items),
        };
        Ok(Stocktaking {
            sorts: from(0, &self.picks),
            chests: from(1, &self.second_picks),
            is_shown_only: self.is_ticked(0),
            variable: Some(variable),
        })
    }
}
