//! The forms of boxes that find something, that leave some of it or that count it.

use super::{Fault, Reading, Terms};
use crate::furniture::ItemId;
use crate::furniture::wired::kind::SelectorKind;
use crate::furniture::wired::selector::{
    Action, Area, Comparison, Filter, Relation, Selector, Sorts, Sought, Surroundings,
};
use crate::furniture::wired::setup::Check;
use crate::furniture::wired::source::{FurniSource, Picks, Source, UserSource};
use crate::furniture::wired::variable::{Holder, Variable};

/// How long the names on a form may be all together, in the client's units.
pub(super) const NAMES_LENGTH: usize = 1_000;

/// How long one of them may be.
pub(super) const NAME_LENGTH: usize = 30;

/// How many there may be.
pub(super) const NAMES: usize = 20;

impl Reading<'_> {
    pub(super) fn selector(
        &self,
        kind: SelectorKind,
        terms: &Terms<'_>,
    ) -> Result<Selector, Fault> {
        Ok(Selector {
            narrows: self.form.narrows,
            inverts: self.form.inverts,
            seeks: self.sought(kind, terms)?,
        })
    }

    fn sought(&self, kind: SelectorKind, terms: &Terms<'_>) -> Result<Sought, Fault> {
        let number = |index: usize| self.number(index).unwrap_or_default();
        Ok(match kind {
            SelectorKind::FurniIn => Sought::FurniIn(Area::new([0, 1, 2, 3].map(number))),
            SelectorKind::PeopleIn => Sought::PeopleIn(Area::new([0, 1, 2, 3].map(number))),
            SelectorKind::FurniNear => Sought::FurniNear(self.surroundings(kind)?),
            SelectorKind::PeopleNear => Sought::PeopleNear(self.surroundings(kind)?),
            SelectorKind::Alike => Sought::Alike {
                picks: Picks {
                    source: self.furni_source(0),
                    items: self.picks.clone(),
                },
                same_state: self.is_ticked(0),
            },
            SelectorKind::High => {
                let (Some(height), Some(comparison)) = (self.number(0), self.number(1)) else {
                    return Err(Fault::Unsaid(kind));
                };
                Sought::High {
                    comparison: Comparison::of(comparison),
                    hundredths: Sought::hundredths(height),
                }
            }
            SelectorKind::OnFurni => Sought::OnFurni {
                relation: Relation::of(number(0)),
                picks: self.furni(),
            },
            SelectorKind::PeopleOnFurni => Sought::PeopleOnFurni(self.furni()),
            SelectorKind::These => Sought::These(self.picks.clone()),
            SelectorKind::FurniSignalled => Sought::FurniSignalled,
            SelectorKind::PeopleSignalled => Sought::PeopleSignalled,
            SelectorKind::Sorts => Sought::Sorts(Sorts::of(number(0))),
            SelectorKind::Players => Sought::Players(Sought::team(number(0))),
            SelectorKind::Doing => {
                // Without a number it is for sitting, as it is with one there is nothing for.
                Sought::Doing(Action::chosen(
                    self.number(0).unwrap_or(-1),
                    &self.form.text,
                ))
            }
            SelectorKind::Named => Sought::Named(self.names()?),
            SelectorKind::Holding => Sought::Holding(number(0)),
            SelectorKind::Members => {
                let group: i32 = self.form.text.trim().parse().unwrap_or_default();
                Sought::Members {
                    is_other: group > 0,
                    group: group.max(0),
                }
            }
            SelectorKind::Elsewhere => Sought::Elsewhere {
                by_all: self.is_ticked(0),
                count: Sought::stacks(number(1)),
                items: self.picks.clone(),
            },
            SelectorKind::FurniHaving => Sought::Having(self.having(Holder::Furni, terms)?),
            SelectorKind::PeopleHaving => Sought::Having(self.having(Holder::User, terms)?),
        })
    }

    fn surroundings(&self, kind: SelectorKind) -> Result<Surroundings, Fault> {
        let [is_person, x, y, ref drawing @ ..] = *self.form.numbers else {
            return Err(Fault::Unsaid(kind));
        };
        let around = if is_person == 1 {
            Source::People(match self.users() {
                users @ (UserSource::Signal | UserSource::Clicked) => users,
                _ => UserSource::Trigger,
            })
        } else {
            Source::Furni(self.furni_source(0))
        };
        Ok(Surroundings {
            around,
            items: if around == Source::Furni(FurniSource::Picked) {
                self.picks.clone()
            } else {
                Vec::new()
            },
            root: Surroundings::root(x, y),
            squares: Surroundings::drawn(drawing),
        })
    }

    fn names(&self) -> Result<String, Fault> {
        let length = |text: &str| text.encode_utf16().count();
        if length(&self.form.text) > NAMES_LENGTH {
            return Err(Fault::TooMuchText);
        }
        let names = Sought::names(&self.form.text);
        if names.split('\t').any(|name| length(name) > NAME_LENGTH) {
            return Err(Fault::NameTooLong);
        }
        // One that is empty between two others counts as well.
        if names.split('\t').count() > NAMES {
            return Err(Fault::TooManyNames);
        }
        Ok(names)
    }

    /// What a condition counts. The client leaves people to be counted, but has always said where furniture
    /// comes from as well, and that is what counts.
    pub(super) fn count(&self) -> Check {
        let source = self.only_source();
        Check::Count {
            comparison: Comparison::of(self.number(2).unwrap_or(1)),
            quantity: Check::quantity(self.number(1).unwrap_or_default()),
            of: Source::Furni(source),
            items: if source == FurniSource::Picked {
                self.present(&self.picks)
            } else {
                Vec::new()
            },
        }
    }

    pub(super) fn filter(&self, of_people: bool) -> Result<Filter, Fault> {
        let amount = self.number(0).or_else(|| self.form.text.parse().ok());
        // Nobody has chosen a variable who has not said how many without it.
        let is_variable = self.is_ticked(1);
        let variable = match self.variable(0, "") {
            Some(Variable::Made(id)) => Some(id),
            Some(Variable::BuiltIn(_)) => None,
            None if Variable::are_sent(&self.form.variables) => None,
            None => self.form.text.trim().parse().ok().map(ItemId::new),
        };
        let variable = variable.filter(|id| is_variable && id.get() > 0);
        if is_variable && variable.is_none() {
            return Err(self.incomplete());
        }
        Ok(Filter {
            of_people,
            amount: Filter::amount(amount.unwrap_or_default()),
            variable,
            holder: Holder::counted(self.number(2).unwrap_or(1)),
            is_random: self.is_ticked(3),
        })
    }
}
