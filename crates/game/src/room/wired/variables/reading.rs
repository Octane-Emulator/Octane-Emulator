//! What variables are for whatever a box is about, and the conditions that ask for it.

use super::{Held, Keeper};
use crate::furniture::ItemId;
use crate::furniture::wired::{Age, Holder, Operand, Order, Quantifier, Subject, Variable};
use crate::room::Room;
use crate::room::chance::Chance;
use crate::room::visitor::Client;
use crate::room::wired::stack::Scene;

/// Something that has variables, or could. What goes with an occasion is had by the stacks that go off then,
/// and there is no telling them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    Occasion,
    Lasting(Keeper),
}

impl Target {
    pub(super) const fn holder(self) -> Holder {
        match self {
            Self::Occasion => Holder::Context,
            Self::Lasting(keeper) => keeper.holder(),
        }
    }
}

/// The numbers that something is done with or compared with: one for all that a box is about, or one for
/// each.
#[derive(Debug)]
pub(super) enum References {
    /// It is always the same.
    Fixed(i64),
    /// It is what a variable is for these.
    Of {
        numbers: Vec<(Target, i64)>,
        /// Whether each only goes by its own.
        is_own: bool,
        /// Whether the numbers of furniture are dealt out to other furniture.
        dealt: Option<Pairing>,
    },
}

impl References {
    /// The number for something, which is so many places along among all that the box is about.
    ///
    /// One that is among those the numbers are of goes by its own. The others go by the one in their place,
    /// and by the first if there is none.
    pub(super) fn number(
        &mut self,
        target: Target,
        index: usize,
        chance: &mut Chance,
    ) -> Option<i64> {
        if let Self::Of {
            numbers,
            is_own: false,
            dealt: Some(pairing),
        } = self
            && target.holder() == Holder::Furni
            && numbers.iter().all(|&(other, _)| other != target)
        {
            return pairing.next(chance);
        }
        self.number_in_place(target, index)
    }

    /// The same, where none are dealt out.
    fn number_in_place(&self, target: Target, index: usize) -> Option<i64> {
        match self {
            Self::Fixed(number) => Some(*number),
            Self::Of {
                numbers, is_own, ..
            } => {
                let own = numbers.iter().find(|&&(other, _)| other == target);
                let others = || numbers.get(index).or_else(|| numbers.first());
                let found = own.or_else(|| others().filter(|_| !is_own));
                found.map(|&(_, number)| number)
            }
        }
    }
}

/// Numbers that are dealt out in any order, and again in another when all have been.
#[derive(Debug)]
pub(super) struct Pairing {
    numbers: Vec<i64>,
    next: usize,
}

impl Pairing {
    /// Deals out some numbers, if there is any choice.
    pub(super) fn new(mut numbers: Vec<i64>, chance: &mut Chance) -> Option<Self> {
        if numbers.len() < 2 {
            return None;
        }
        chance.shuffle(&mut numbers);
        Some(Self { numbers, next: 0 })
    }

    pub(super) fn next(&mut self, chance: &mut Chance) -> Option<i64> {
        if self.next >= self.numbers.len() {
            chance.shuffle(&mut self.numbers);
            self.next = 0;
        }
        self.next += 1;
        self.numbers.get(self.next - 1).copied()
    }
}

impl<C: Client> Room<C> {
    /// Whatever a box is about, as far as it is in the room.
    pub(super) fn targets(&self, what: &Subject, scene: &Scene) -> Vec<Target> {
        let lasting = |keepers: Vec<Keeper>| keepers.into_iter().map(Target::Lasting).collect();
        match what.holder {
            Holder::User => {
                let people = self.people_for(what.users, scene).into_iter();
                lasting(people.filter_map(|who| self.keeper_of(who)).collect())
            }
            Holder::Furni => {
                let pieces = self.others_for(&what.furni, scene).into_iter();
                lasting(pieces.map(Keeper::Piece).collect())
            }
            Holder::Context => vec![Target::Occasion],
            Holder::Room => vec![Target::Lasting(Keeper::Room)],
        }
    }

    /// What a variable that a box makes is for something, if it has it.
    pub(super) fn held(&self, target: Target, variable: ItemId, scene: &Scene) -> Option<&Held> {
        match target {
            Target::Occasion => self.wired.scopes.get(scene.scope, variable),
            Target::Lasting(keeper) => self.wired.values.get((keeper, variable)),
        }
    }

    /// Whether something has a variable. The room has all of its own.
    pub(super) fn has(&self, target: Target, variable: &Variable, scene: &Scene) -> bool {
        match variable {
            Variable::BuiltIn(name) => self.has_fact(target, name, scene),
            Variable::Made(id) if target == Target::Lasting(Keeper::Room) => {
                self.wired.maker(*id, Holder::Room).is_some()
            }
            Variable::Made(id) => self.held(target, *id, scene).is_some(),
        }
    }

    /// The number of a variable that something has. One that a box makes is zero for what does not have it,
    /// unless it goes with an occasion.
    pub(super) fn number_of(
        &self,
        target: Target,
        variable: &Variable,
        scene: &Scene,
    ) -> Option<i64> {
        let id = match variable {
            Variable::BuiltIn(name) => return self.fact(target, name, scene),
            Variable::Made(id) => *id,
        };
        let maker = self.wired.maker(id, target.holder())?;
        if !maker.has_value {
            return None;
        }
        let number = self.held(target, id, scene).and_then(|held| held.number);
        match target {
            Target::Occasion => number,
            Target::Lasting(_) => Some(number.unwrap_or_default()),
        }
        .map(i64::from)
    }

    /// The number of a variable that a box makes, if something has it.
    pub(super) fn number_had(
        &self,
        target: Target,
        variable: ItemId,
        scene: &Scene,
    ) -> Option<i32> {
        if !self.has(target, &Variable::Made(variable), scene) {
            return None;
        }
        let number = self
            .held(target, variable, scene)
            .and_then(|held| held.number);
        match target {
            Target::Occasion => number,
            Target::Lasting(_) => Some(number.unwrap_or_default()),
        }
    }

    /// The number of a variable for the first of what has it that a box goes by.
    pub(in crate::room::wired) fn number_by(&self, what: &Subject, scene: &Scene) -> Option<i32> {
        let variable = what.variable.as_ref()?;
        let number = |target| match variable {
            Variable::BuiltIn(_) => {
                let number = self.number_of(target, variable, scene)?;
                i32::try_from(number).ok()
            }
            Variable::Made(id) => {
                let maker = self.wired.maker(*id, what.holder)?;
                let number = || self.number_had(target, *id, scene);
                maker.has_value.then(number).flatten()
            }
        };
        self.targets(what, scene).into_iter().find_map(number)
    }

    /// The number of a variable for the first that has it, among what `beside` says the box is about.
    pub(super) fn first_number(
        &self,
        by: &Operand,
        beside: &Subject,
        scene: &Scene,
    ) -> Option<i32> {
        if !by.is_variable {
            return Some(by.number);
        }
        let variable = by.made()?;
        let of = Subject {
            holder: by.what.holder,
            ..beside.clone()
        };
        let holder = of.holder;
        if holder != Holder::Context && self.wired.maker(variable, holder).is_none() {
            return None;
        }
        let targets = self.targets(&of, scene).into_iter();
        let named = Variable::Made(variable);
        let mut numbers = targets.filter(|&target| self.has(target, &named, scene));
        self.number_had(numbers.next()?, variable, scene)
    }

    /// The numbers that `with` stands for, for a box that is about `what`. There are none if it goes by a
    /// variable that nothing has a number of.
    pub(super) fn references(
        &self,
        what: &Subject,
        with: &Operand,
        scene: &Scene,
    ) -> Option<References> {
        if !with.is_variable {
            return Some(References::Fixed(with.number.into()));
        }
        let variable = with.what.variable.as_ref()?;
        let of = if with.is_own { what } else { &with.what };
        let of = Subject {
            holder: with.what.holder,
            ..of.clone()
        };
        let targets = self.targets(&of, scene).into_iter();
        let numbers =
            targets.filter_map(|target| Some((target, self.number_of(target, variable, scene)?)));
        let numbers: Vec<_> = numbers.collect();
        (!numbers.is_empty()).then_some(References::Of {
            numbers,
            is_own: with.is_own && what.holder == with.what.holder,
            dealt: None,
        })
    }

    /// Whether something, or all of it, has a variable.
    pub(in crate::room::wired) fn is_had(
        &self,
        what: &Subject,
        quantifier: Quantifier,
        scene: &Scene,
    ) -> bool {
        let Some(variable) = &what.variable else {
            return false;
        };
        let targets = self.targets(what, scene);
        quantifier.holds(targets, |target| self.has(target, variable, scene))
    }

    /// Whether the number of a variable compares with another as it is to.
    pub(in crate::room::wired) fn compares(
        &self,
        what: &Subject,
        order: Order,
        with: &Operand,
        quantifier: Quantifier,
        scene: &Scene,
    ) -> bool {
        let Some(variable) = &what.variable else {
            return false;
        };
        let references = self.references(what, with, scene);
        let targets = self.targets(what, scene).into_iter().enumerate();
        quantifier.holds(targets, |(index, target)| {
            let number = self.number_of(target, variable, scene);
            let references = references.as_ref();
            let other = references.and_then(|all| all.number_in_place(target, index));
            number
                .zip(other)
                .is_some_and(|(number, other)| order.holds(number, other))
        })
    }

    /// Whether it is as long as it is to be since something got a variable, or since it changed.
    pub(in crate::room::wired) fn is_aged(&self, age: &Age, scene: &Scene) -> bool {
        let time = self.first_number(&age.time, &age.what, scene);
        let (Some(variable), Some(time)) = (age.what.made(), time) else {
            return false;
        };
        let time = i64::from(Age::time(time)).saturating_mul(age.unit.millis());
        let now = self.wired.time();
        age.quantifier
            .holds(self.targets(&age.what, scene), |target| {
                let Some(held) = self.held(target, variable, scene) else {
                    return false;
                };
                let since = if age.is_since_change {
                    held.changed
                } else if target == Target::Lasting(Keeper::Room) {
                    0
                } else {
                    held.since
                };
                if since <= 0 {
                    return false;
                }
                let gone_by = (now - i64::from(since) * 1_000).max(0);
                if age.is_older {
                    gone_by > time
                } else {
                    gone_by < time
                }
            })
    }
}
