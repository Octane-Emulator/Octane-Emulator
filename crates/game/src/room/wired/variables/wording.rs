//! What variables are in the messages of a stack, and in what somebody says.

use std::sync::Arc;

use super::changes::Sign;
use super::reading::Target;
use super::{Held, Keeper};
use crate::furniture::ItemId;
use crate::furniture::wired::{FurniSource, Holder, Subject, Variable};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::Wired;
use crate::room::wired::stack::Scene;

/// What is written where something does not have a variable, or one without a number.
const NOTHING: &str = "null";

impl Wired {
    /// A variable that goes with an occasion, as it is for a stack that has just got it with this number. It is
    /// nothing if there is no such variable, or no number goes with it.
    pub(in crate::room::wired) fn new_for_a_stack(
        &self,
        variable: ItemId,
        number: i32,
    ) -> Option<Held> {
        let maker = self.own_maker(variable, Holder::Context)?;
        let now = self.seconds();
        maker.has_value.then_some(Held {
            number: Some(number),
            since: now,
            changed: now,
        })
    }
}

impl<C: Client> Room<C> {
    /// What a variable is for all that has it, with the number of each or what it is called. There is nothing to
    /// say at all if none is chosen, or if the box that makes it is gone.
    pub(in crate::room::wired) fn numbers_in_words(
        &mut self,
        what: &Subject,
        in_words: bool,
        scene: &Scene,
    ) -> Option<Vec<String>> {
        let variable = what.variable.as_ref()?;
        if let Variable::Made(id) = variable {
            // One that goes with an occasion is not taken for one of the others, nor the other way round.
            let holders: &[Holder] = match what.holder {
                Holder::Context => &[Holder::Context],
                Holder::User | Holder::Furni | Holder::Room => {
                    &[Holder::User, Holder::Furni, Holder::Room]
                }
            };
            let is_known = holders.iter().any(|&of| self.known(*id, of).is_some());
            if !is_known && self.ground.arrangement.item(*id).is_none() {
                return None;
            }
        }
        if let Some(layout) = self.layout_of(what).map(Arc::clone) {
            return Some(self.cells_in_words(what, &layout, scene));
        }
        let is_found = what.holder == Holder::Furni && what.furni.source == FurniSource::Selector;
        let targets = if is_found {
            let found = self.found_anew(scene).into_iter();
            found.map(|id| Target::Lasting(Keeper::Piece(id))).collect()
        } else {
            self.targets(what, scene)
        };
        let words = targets
            .into_iter()
            .filter_map(|target| self.in_words(target, variable, in_words, scene));
        Some(words.filter(|words| !words.is_empty()).collect())
    }

    /// What a variable is for one of them. The room and what goes with an occasion have nothing to say if there
    /// is no number.
    fn in_words(
        &self,
        target: Target,
        variable: &Variable,
        in_words: bool,
        scene: &Scene,
    ) -> Option<String> {
        let is_one_of_many = matches!(
            target,
            Target::Lasting(Keeper::Somebody(_) | Keeper::Piece(_))
        );
        let nothing = || is_one_of_many.then(|| NOTHING.to_owned());
        let id = match variable {
            Variable::BuiltIn(name) => {
                let is_number = !is_one_of_many || target.holder().has_number(name);
                let number = self.fact(target, name, scene).filter(|_| is_number);
                let called = |number: i64| {
                    let text = target.holder().name_of(name, number).filter(|_| in_words);
                    text.map_or_else(|| number.to_string(), ToOwned::to_owned)
                };
                return number.map(called).or_else(nothing);
            }
            Variable::Made(id) => *id,
        };
        let held = self.held(target, id, scene);
        let number = match target {
            Target::Occasion => held?.number?,
            Target::Lasting(Keeper::Room) => held.and_then(|held| held.number).unwrap_or_default(),
            Target::Lasting(_) => {
                let known = self.known(id, target.holder());
                let is_number = known.is_none_or(|known| known.has_number);
                match held.filter(|_| is_number) {
                    Some(held) => held.number.unwrap_or_default(),
                    None => return nothing(),
                }
            }
        };
        let naming = self.naming(id, target.holder()).filter(|_| in_words);
        Some(naming.map_or_else(
            || number.to_string(),
            |naming| naming.name_of(number.into()),
        ))
    }

    /// The number of a variable for the first that has one, or what that is called.
    pub(in crate::room::wired) fn first_in_words(
        &self,
        what: &Subject,
        in_words: bool,
        scene: &Scene,
    ) -> Option<String> {
        let what = &*self.pointed(what, scene);
        let number = self.number_by(what, scene)?;
        let naming = match &what.variable {
            Some(Variable::Made(id)) if in_words => self.naming(*id, what.holder),
            _ => None,
        };
        Some(naming.map_or_else(
            || number.to_string(),
            |naming| naming.name_of(number.into()),
        ))
    }

    /// The number that is caught of what somebody says, for a variable that goes with an occasion.
    pub(in crate::room::wired) fn number_caught(
        &self,
        variable: ItemId,
        in_words: bool,
        words: &str,
    ) -> Option<i32> {
        if in_words {
            self.naming(variable, Holder::Context)?.number_of(words)
        } else {
            words
                .trim_matches(|character| character <= ' ')
                .parse()
                .ok()
        }
    }

    /// Has a stack have a variable of its own that something has been caught for, or changes the one it has.
    pub(in crate::room::wired) fn keep_for(
        &mut self,
        scene: &Scene,
        variable: ItemId,
        number: i32,
    ) {
        let maker = self.wired.own_maker(variable, Holder::Context);
        let Some(has_value) = maker.map(|maker| maker.has_value) else {
            return;
        };
        let now = self.wired.seconds();
        let held = Held {
            number: has_value.then_some(number),
            since: now,
            changed: now,
        };
        let scopes = &mut self.wired.scopes;
        if !scopes.give(scene.scope, variable, held, false) && has_value {
            scopes.set(scene.scope, variable, number, now);
        }
    }

    /// Has the box that makes a variable show that it was given.
    pub(in crate::room::wired) fn show_as_given(&mut self, variable: ItemId) {
        self.show_sign(variable, Sign::Given);
    }
}
