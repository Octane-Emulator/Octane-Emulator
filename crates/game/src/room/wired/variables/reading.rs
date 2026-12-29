//! What variables are for whatever a box is about, and the conditions that ask for it.

use super::{Keeper, Place};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Age, Holder, Operand, Order, Quantifier, Subject, Variable, is_marked,
};
use crate::room::Room;
use crate::room::chance::Chance;
use crate::room::visitor::Client;
use crate::room::wired::stack::Scene;

/// Something that has variables, or could. What goes with an occasion is had by the stacks that go off then,
/// and there is no telling them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::room::wired) enum Target {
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

/// What a variable is, for those who only count so far. A number out of a table is the greatest or least there is for them if
/// it is beyond that, and any other is none.
pub(super) fn small(of: &Variable, number: i64) -> Option<i32> {
    let is_in_a_table =
        matches!(of, Variable::BuiltIn(name) if is_marked(name) || name.starts_with("@array."));
    let number = if is_in_a_table {
        number.clamp(i32::MIN.into(), i32::MAX.into())
    } else {
        number
    };
    i32::try_from(number).ok()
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
    pub(super) fn number_in_place(&self, target: Target, index: usize) -> Option<i64> {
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

    /// Whether something has a variable. The room has all of its own.
    pub(in crate::room::wired) fn has(
        &self,
        target: Target,
        variable: &Variable,
        scene: &Scene,
    ) -> bool {
        match variable {
            Variable::BuiltIn(name) => self.has_fact(target, name, scene),
            Variable::Made(id) => {
                let is_the_rooms = || {
                    let is_own = self.wired.maker(*id, Holder::Room).is_some();
                    is_own && !self.wired.is_echo(*id)
                };
                self.held(target, *id, scene).is_some()
                    || (target == Target::Lasting(Keeper::Room) && is_the_rooms())
            }
        }
    }

    /// The number of a variable that something has. One that a box makes is zero for what does not have it,
    /// unless it goes with an occasion.
    pub(in crate::room::wired) fn number_of(
        &self,
        target: Target,
        variable: &Variable,
        scene: &Scene,
    ) -> Option<i64> {
        let id = match variable {
            Variable::BuiltIn(name) => return self.fact(target, name, scene),
            Variable::Made(id) => *id,
        };
        if !self.known(id, target.holder())?.has_number {
            return None;
        }
        let number = self.held(target, id, scene).and_then(|held| held.number);
        match target {
            Target::Occasion => number,
            Target::Lasting(_) => Some(number.unwrap_or_default()),
        }
        .map(i64::from)
    }

    /// The number of a variable something has for longer than an occasion, if it has it. The room has all of its own, but
    /// not what is worked out of one that nobody has set yet.
    pub(in crate::room::wired) fn number_kept(&self, place: Place) -> Option<i32> {
        let (keeper, variable) = place;
        let is_the_rooms = || {
            let maker = self.wired.own_maker(variable, Holder::Room);
            let is_own = keeper == Keeper::Room && maker.is_some();
            is_own.then_some(0)
        };
        let held = self.kept(place);
        let number = held.map(|held| held.number.unwrap_or_default());
        number.or_else(is_the_rooms)
    }

    /// The number of a variable that a box makes, if something has it. The room has a number for all of its own,
    /// also for what is worked out of one that nobody has set yet.
    pub(super) fn number_had(
        &self,
        target: Target,
        variable: ItemId,
        scene: &Scene,
    ) -> Option<i32> {
        if target == Target::Lasting(Keeper::Room) {
            self.known(variable, Holder::Room)?;
        } else if !self.has(target, &Variable::Made(variable), scene) {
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

    /// The number of a variable for the first of what has it that a box goes by, as near to it as those it is for can count.
    pub(in crate::room::wired) fn number_by(&self, what: &Subject, scene: &Scene) -> Option<i32> {
        let what = &*self.pointed(what, scene);
        let mut targets = self.targets(what, scene).into_iter();
        targets.find_map(|target| self.number_at(what, target, scene))
    }

    /// The same for each that has it.
    pub(in crate::room::wired) fn numbers_by(&self, what: &Subject, scene: &Scene) -> Vec<i32> {
        let what = &*self.pointed(what, scene);
        let targets = self.targets(what, scene).into_iter();
        targets
            .filter_map(|target| self.number_at(what, target, scene))
            .collect()
    }

    fn number_at(&self, what: &Subject, target: Target, scene: &Scene) -> Option<i32> {
        match what.variable.as_ref()? {
            variable @ Variable::BuiltIn(_) => {
                let number = self.number_of(target, variable, scene)?;
                small(variable, number)
            }
            Variable::Made(id) => {
                let known = self.known(*id, what.holder)?;
                let number = || self.number_had(target, *id, scene);
                known.has_number.then(number).flatten()
            }
        }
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
        if holder != Holder::Context && self.known(variable, holder).is_none() {
            return None;
        }
        let mut targets = self.targets(&of, scene).into_iter();
        targets.find_map(|target| self.number_had(target, variable, scene))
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
        if self.layout_of(&with.what).is_some() {
            return self.references_in_tables(what, with, scene);
        }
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
        by_row: bool,
        quantifier: Quantifier,
        scene: &Scene,
    ) -> bool {
        let what = &*self.pointed(what, scene);
        let Some(variable) = &what.variable else {
            return false;
        };
        if self.layout_of(what).is_some() {
            return self.has_table(what, by_row, quantifier, scene);
        }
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
        let (what, with) = (self.pointed(what, scene), self.pointed_number(with, scene));
        let (what, with) = (&*what, &*with);
        let Some(variable) = &what.variable else {
            return false;
        };
        if self.layout_of(what).is_some() {
            return self.compares_in_tables(what, order, with, quantifier, scene);
        }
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
        let age = &*self.pointed_age(age, scene);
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

#[cfg(test)]
mod tests {
    use super::{Variable, small};

    #[test]
    fn a_number_out_of_a_table_is_as_near_as_can_be() {
        let many = 5_000_000_000;
        let small = |name: &str, number| small(&Variable::BuiltIn(name.to_owned()), number);
        for name in ["best.points", "@array.best.points", "@array.new_value"] {
            assert_eq!(small(name, many), Some(i32::MAX), "{name}");
            assert_eq!(small(name, -many), Some(i32::MIN), "{name}");
            assert_eq!(small(name, -7), Some(-7), "{name}");
        }
        assert_eq!(small("@event.variable_update.old_value", many), None);
        assert_eq!(small("@state", 3), Some(3));
    }
}
