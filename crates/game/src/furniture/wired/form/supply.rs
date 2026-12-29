//! The forms of boxes that put furniture in a room, take it out or have people get it.

use super::variable::typed_number;
use super::{Fault, Reading, Terms};
use crate::floor::Direction;
use crate::furniture::wired::gift::Bounty;
use crate::furniture::wired::kind::EffectKind;
use crate::furniture::wired::source::{FurniSource, Picks};
use crate::furniture::wired::supply::{
    DoubleHeight, Doubling, Endowing, Making, Model, Supply, SupplyFault, SupplyKind,
};
use crate::furniture::wired::variable::{Holder, Operand, Subject, Variable};
use crate::furniture::{ItemId, Mount};

impl Reading<'_> {
    pub(super) fn supply(&self, kind: SupplyKind, terms: &Terms<'_>) -> Result<Supply, Fault> {
        match kind {
            SupplyKind::Double => self.doubling(terms).map(Supply::Double),
            SupplyKind::Dissolve => Ok(Supply::Dissolve(self.dissolved())),
            SupplyKind::Make => self.making(terms).map(Supply::Make),
            SupplyKind::Return => {
                self.demand_all()?;
                let source = self.form.furni_sources.first();
                let source = source.map(|&source| FurniSource::of(source).unwrap_or_default());
                Ok(Supply::Return {
                    picks: Picks {
                        source: source.unwrap_or(FurniSource::Picked),
                        items: self.picks.clone(),
                    },
                    is_for_good: self.is_ticked(0),
                })
            }
            SupplyKind::Endow => self.endowing(terms).map(Supply::Endow),
        }
    }

    /// The boxes that make the variables on the form, by their names or, from older clients, by their numbers.
    fn makers(&self) -> [Option<ItemId>; 2] {
        let sent = &self.form.variables;
        let are_sent = Variable::are_sent(sent);
        let mut typed = self.form.text.split('\t');
        std::array::from_fn(|index| {
            let typed = typed.next().unwrap_or_default();
            let variable = if are_sent {
                sent.get(index).and_then(|name| Variable::sent(name))
            } else {
                typed_number(typed)
            };
            match variable? {
                Variable::Made(id) => Some(id),
                Variable::BuiltIn(_) => None,
            }
        })
    }

    fn doubling(&self, terms: &Terms<'_>) -> Result<Doubling, Fault> {
        let number = |index: usize| self.number(index).unwrap_or_default();
        let [variable, other] = self.makers();
        let (has_variable, is_variable) = (self.is_ticked(6), self.is_ticked(7));
        if has_variable {
            let has_number = variable.and_then(|variable| terms.can_be_had_by_furniture(variable));
            let has_number = has_number.ok_or(Fault::Variable)?;
            if has_number && is_variable && other.is_none() {
                return Err(Fault::NoVariable);
            }
        }
        if self.picks.len() > Doubling::MOST {
            return Err(Fault::Supply(SupplyFault::TooMuch));
        }
        Ok(Doubling {
            models: self.models()?,
            is_elsewhere: self.is_ticked(1),
            height: DoubleHeight::of(number(2)),
            columns: Doubling::offset(number(3)),
            rows: Doubling::offset(number(4)),
            rise: Doubling::raised(number(5)),
            is_at_person: self.is_ticked(0),
            users: self.people_in(0),
            beside: self.furni_source(1),
            has_variable,
            variable,
            number: Operand {
                is_variable,
                number: number(8),
                what: Subject {
                    variable: other.map(Variable::Made),
                    holder: self.number(9).map_or(Holder::Furni, Holder::counted),
                    furni: Picks {
                        source: self.furni_source(2),
                        items: Vec::new(),
                    },
                    users: self.people_in(1),
                    cell: None,
                },
                ..Operand::default()
            },
        })
    }

    /// What was picked on the floor, as it is now.
    fn models(&self) -> Result<Vec<Model>, Fault> {
        let picked = self.picks.iter();
        let lying = picked.filter_map(|&id| self.arrangement.floor_item(id));
        let models = lying.map(|lies| {
            let item = &lies.item;
            if !Doubling::can_be_of(&item.definition) {
                return Err(Fault::Supply(SupplyFault::Unique));
            }
            Ok(Model {
                id: item.id,
                article: item.definition.id,
                square: (lies.position.x.into(), lies.position.y.into()),
                z: lies.z,
                rotation: lies.rotation.rotation().into(),
                state: Some(item.state.clone()),
            })
        });
        models.collect()
    }

    /// The furniture whose doubles go. That of an older box may still be what was picked for it.
    fn dissolved(&self) -> Picks {
        let source = self.only_source();
        let items = if source == FurniSource::Picked {
            self.present(&self.picks)
        } else {
            Vec::new()
        };
        Picks { source, items }
    }

    fn making(&self, terms: &Terms<'_>) -> Result<Making, Fault> {
        if terms.bounty == Bounty::Nothing {
            return Err(self.incomplete());
        }
        let &[article, amount, place, column, row, way, ..] = self.form.numbers.as_slice() else {
            return Err(Fault::TooFewNumbers(EffectKind::Supply(SupplyKind::Make)));
        };
        let what = terms.articles.get(article).filter(|_| article > 0);
        if !what.is_some_and(|what| what.mount == Mount::Floor) {
            return Err(Fault::Supply(SupplyFault::Article));
        }
        Ok(Making {
            article,
            amount: Making::amount(amount),
            is_elsewhere: place == 1,
            square: Making::square(column, row),
            facing: Direction::from_rotation(way),
        })
    }

    fn endowing(&self, terms: &Terms<'_>) -> Result<Endowing, Fault> {
        if terms.bounty == Bounty::Nothing {
            return Err(self.incomplete());
        }
        let &[article, amount, way, ..] = self.form.numbers.as_slice() else {
            return Err(Fault::TooFewNumbers(EffectKind::Supply(SupplyKind::Endow)));
        };
        if article <= 0 || terms.articles.get(article).is_none() {
            return Err(Fault::Supply(SupplyFault::Article));
        }
        Ok(Endowing {
            article,
            amount: Endowing::amount(amount),
            is_taken: way == 1,
            users: self.users(),
        })
    }
}
