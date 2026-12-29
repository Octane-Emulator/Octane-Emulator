//! What becomes of a variable of somebody when something they were shown is over.
//!
//! The effect that has shown it is long done by then, and so is its stack. What it goes by is what it would have been about,
//! and the number is what that is once it is over.

use crate::furniture::ItemId;
use crate::furniture::wired::{Holder, Operation, Subject, Variable};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::event::Who;
use crate::room::wired::stack::Scene;
use crate::room::wired::variables::scopes::Luggage;

/// What is done to a variable then.
#[derive(Debug, Clone)]
pub(in crate::room::wired) struct Outcome {
    /// The variable, which people have.
    pub(in crate::room::wired) variable: ItemId,
    /// What is done with its number.
    pub(in crate::room::wired) operation: Operation,
    /// The number that is done with.
    pub(in crate::room::wired) by: By,
}

/// Where the number comes from that is done with.
#[derive(Debug, Clone)]
pub(in crate::room::wired) enum By {
    /// It is always this.
    Number(i32),
    /// It is what a variable is, or nothing if it is none.
    Variable(Option<Box<Reference>>),
}

/// A variable that is looked up later, as a stack would have done.
#[derive(Debug, Clone)]
pub(in crate::room::wired) struct Reference {
    what: Subject,
    scene: Scene,
    luggage: Luggage,
}

impl<C: Client> Room<C> {
    /// Remembers what a stack would look up now, for later.
    pub(in crate::room::wired) fn refer_later(&self, what: Subject, scene: &Scene) -> Reference {
        Reference {
            what,
            scene: scene.clone(),
            luggage: self.wired.scopes.pack(scene.scope),
        }
    }

    /// The variable that one stands for which a stack goes by, or that itself if it stands for none.
    pub(in crate::room::wired) fn meant(&self, variable: ItemId, scene: &Scene) -> Option<ItemId> {
        let what = Subject {
            variable: Some(Variable::Made(variable)),
            holder: Holder::User,
            ..Subject::default()
        };
        self.pointed(&what, scene).made()
    }

    /// The number that any of those have for it who have the variable a box goes by. Only one that a box makes counts.
    pub(in crate::room::wired) fn any_number(
        &mut self,
        what: &Subject,
        scene: &Scene,
    ) -> Option<i32> {
        let what = self.pointed(what, scene).into_owned();
        let variable = what.made()?;
        if what.holder != Holder::Context {
            self.known(variable, what.holder)?;
        }
        let targets = self.targets(&what, scene).into_iter();
        let numbers = targets.filter_map(|target| self.number_had(target, variable, scene));
        let numbers: Vec<i32> = numbers.collect();
        self.chance.pick(&numbers).copied()
    }

    /// Does with the variable of somebody what is to be done with it, if they have it.
    pub(in crate::room::wired) fn bring_about(&mut self, visit: VisitId, outcome: &Outcome) {
        let known = self.known(outcome.variable, Holder::User);
        let keeper = self.keeper_of(Who::Visitor(visit));
        let Some(keeper) = keeper.filter(|_| known.is_some_and(super::known::Known::is_set)) else {
            return;
        };
        let by = match &outcome.by {
            By::Number(number) => Some(*number),
            By::Variable(reference) => reference
                .as_ref()
                .and_then(|reference| self.look_up(reference)),
        };
        if by.is_none() && !outcome.operation.is_alone() {
            return;
        }
        let place = (keeper, outcome.variable);
        let number = self.kept(place).and_then(|held| held.number);
        let number = self.reckon(
            number.unwrap_or_default(),
            outcome.operation,
            by.unwrap_or_default(),
        );
        self.set(place, number);
    }

    fn look_up(&mut self, reference: &Reference) -> Option<i32> {
        let luggage = reference.luggage.clone();
        let scene = Scene {
            scope: Some(self.wired.scopes.unpack(None, luggage)),
            ..reference.scene.clone()
        };
        let number = self.any_number(&reference.what, &scene);
        if !self.wired.is_at_work() {
            self.wired.scopes.clear();
        }
        number
    }
}
