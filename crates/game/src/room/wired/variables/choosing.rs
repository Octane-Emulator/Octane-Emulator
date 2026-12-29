//! What selectors find by a variable, and the extras that leave the first of it.

use std::cmp::Reverse;

use super::Keeper;
use super::reading::{Target, small};
use crate::furniture::ItemId;
use crate::furniture::wired::{Having, Rank, Ranking, Variable};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::event::Who;
use crate::room::wired::stack::Scene;

impl<C: Client> Room<C> {
    /// The furniture that has a variable as a selector wants it to. It has to be on the floor.
    pub(in crate::room::wired) fn furniture_having(
        &self,
        having: &Having,
        scene: &Scene,
    ) -> Vec<ItemId> {
        let pieces = self.ground.arrangement.floor_items();
        let pieces: Vec<ItemId> = pieces.map(|piece| piece.item.id).collect();
        self.those_having(pieces, having, scene, |id| Some(Keeper::Piece(id)))
    }

    /// Whoever among some people has a variable that way.
    pub(in crate::room::wired) fn people_having(
        &self,
        people: Vec<Who>,
        having: &Having,
        scene: &Scene,
    ) -> Vec<Who> {
        self.those_having(people, having, scene, |who| self.keeper_of(who))
    }

    fn those_having<T: Copy>(
        &self,
        of: Vec<T>,
        having: &Having,
        scene: &Scene,
        keeper: impl Fn(T) -> Option<Keeper>,
    ) -> Vec<T> {
        let having = &*self.pointed_having(having, scene);
        let Some(variable) = &having.variable else {
            return Vec::new();
        };
        let with = &having.with;
        let is_own = with.is_variable && with.is_own;
        // What the others go by is only looked up once.
        // Even where each has its own, it is told if there is nothing.
        let shared = having
            .by_number
            .then(|| self.shared_number(having, scene))
            .flatten();
        let own = |target| match &with.what.variable {
            // Each of its own only goes by variables that boxes make.
            Some(Variable::Made(id)) => self.number_had(target, *id, scene).map(i64::from),
            _ => None,
        };
        let is_so = |one: &T| {
            let Some(target) = keeper(*one).map(Target::Lasting) else {
                return false;
            };
            if !having.by_number {
                return self.has(target, variable, scene);
            }
            let other = if is_own {
                own(target)
            } else {
                shared.as_ref().and_then(|shared| shared.of(target))
            };
            let number = self.number_of(target, variable, scene);
            let both = number.zip(other);
            both.is_some_and(|(number, other)| having.order.holds(number, other))
        };
        of.into_iter().filter(is_so).collect()
    }

    /// The numbers a selector compares with that do not differ from one to the other by whose they are.
    fn shared_number(&self, having: &Having, scene: &Scene) -> Option<Shared> {
        let with = &having.with;
        if !with.is_variable {
            return Some(Shared::Fixed(with.number.into()));
        }
        let variable = with.what.variable.as_ref()?;
        if let Variable::Made(id) = variable
            && !self.known(*id, with.what.holder)?.has_number
        {
            return None;
        }
        let targets = self.targets(&with.what, scene).into_iter();
        let numbers = targets.filter_map(|target| {
            let number = self.number_of(target, variable, scene)?;
            Some((target, number))
        });
        Some(Shared::Of(numbers.collect()))
    }

    /// The first so many of some furniture or people, in the order of a variable, that have it. Of those that
    /// are alike in that the ones with the lower numbers come first. `known` says what has the variable, and
    /// the number it is known by.
    pub(in crate::room::wired) fn first_of<T: Copy>(
        &self,
        of: impl Iterator<Item = T>,
        ranking: &Ranking,
        scene: &Scene,
        known: impl Fn(T) -> (Option<Keeper>, i32),
    ) -> Vec<T> {
        let mut of = of.peekable();
        let Some(variable) = ranking.variable.as_ref().filter(|_| of.peek().is_some()) else {
            return of.collect();
        };
        let variable = self.pointed_name(variable, scene);
        let Some(variable) = variable.as_deref() else {
            return Vec::new();
        };
        let amount = &ranking.amount;
        let most = if amount.is_variable {
            Ranking::amount(self.first_with_a_number(ranking, scene).unwrap_or_default())
        } else {
            amount.number
        };
        let most = usize::try_from(most).unwrap_or_default();
        let place = |one: T| {
            let (keeper, id) = known(one);
            let place = self.place_of(Target::Lasting(keeper?), variable, ranking.rank, scene)?;
            Some((place, id, one))
        };
        let mut all: Vec<_> = of.filter_map(place).collect();
        match ranking.rank {
            Rank::Highest | Rank::Newest | Rank::LastChanged => {
                all.sort_by_key(|&(place, id, _)| (Reverse(place), id));
            }
            Rank::Lowest | Rank::Oldest | Rank::LongestUnchanged => {
                all.sort_by_key(|&(place, id, _)| (place, id));
            }
        }
        all.into_iter().take(most).map(|(_, _, one)| one).collect()
    }

    /// How many an extra leaves, by the first there is a number for.
    fn first_with_a_number(&self, ranking: &Ranking, scene: &Scene) -> Option<i32> {
        let what = &*self.pointed(&ranking.amount.what, scene);
        let variable = what.variable.as_ref()?;
        let mut targets = self.targets(what, scene).into_iter();
        let number = targets.find_map(|target| self.number_of(target, variable, scene))?;
        small(variable, number)
    }

    /// What something is put in order by. There is nothing to go by if it does not have the variable, or if
    /// that is without a number and the number matters. What is there by itself has been for ever.
    fn place_of(
        &self,
        target: Target,
        variable: &Variable,
        rank: Rank,
        scene: &Scene,
    ) -> Option<i64> {
        let id = match variable {
            Variable::Made(id) => *id,
            Variable::BuiltIn(_) => {
                let number = self.number_of(target, variable, scene)?;
                return Some(if rank.is_by_number() { number } else { 0 });
            }
        };
        let known = self.known(id, target.holder())?;
        if rank.is_by_number() && !known.has_number {
            return None;
        }
        let held = self.held(target, id, scene)?;
        Some(match rank {
            Rank::Highest | Rank::Lowest => held.number.unwrap_or_default().into(),
            Rank::Oldest | Rank::Newest => held.since.into(),
            Rank::LongestUnchanged | Rank::LastChanged => held.changed.into(),
        })
    }
}

/// The numbers a selector compares with.
#[derive(Debug)]
enum Shared {
    /// It is always the same.
    Fixed(i64),
    /// It is what a variable is for these. What is not among them goes by the first.
    Of(Vec<(Target, i64)>),
}

impl Shared {
    fn of(&self, target: Target) -> Option<i64> {
        match self {
            Self::Fixed(number) => Some(*number),
            Self::Of(numbers) => {
                let own = numbers.iter().find(|&&(other, _)| other == target);
                own.or_else(|| numbers.first()).map(|&(_, number)| number)
            }
        }
    }
}
