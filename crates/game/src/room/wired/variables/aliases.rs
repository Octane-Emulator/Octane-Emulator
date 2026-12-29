//! Variables that go by another name.
//!
//! An [echo](crate::furniture::wired::Echo) is had by whatever has the variable it stands for. What is done to it is done to
//! that, and triggers hear of both. A [pointer](crate::furniture::wired::Pointer) is nothing by itself: what goes by one
//! goes by the variable it stands for just then, which a number that goes with the occasion says.

use std::borrow::Cow;

use super::known::Known;
use super::news::became;
use super::{Held, Keeper, Place};
use crate::furniture::ItemId;
use crate::furniture::wired::{
    Age, Deed, Having, Holder, Maker, Operand, Pointer, Setup, Subject, Variable, VariableWatch,
};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::Wired;
use crate::room::wired::moves::Manner;
use crate::room::wired::stack::Scene;
use crate::room::wired::variables::reading::Target;

impl Wired {
    /// Whether a box has a variable go by one more name.
    pub(super) fn is_echo(&self, id: ItemId) -> bool {
        matches!(self.setup(id).map(|setup| &**setup), Some(Setup::Echo(_)))
    }

    /// The variable a box makes for some sort of thing, unless that only stands for another.
    pub(super) fn own_maker(&self, id: ItemId, holder: Holder) -> Option<&Maker> {
        self.maker(id, holder)
            .filter(|_| !self.stands_for_another(id))
    }

    /// Whether what a box makes is no variable of its own.
    pub(super) fn stands_for_another(&self, id: ItemId) -> bool {
        self.is_echo(id) || self.pointer(id).is_some()
    }

    pub(super) fn pointer(&self, id: ItemId) -> Option<&Pointer> {
        match &**self.setup(id)? {
            Setup::Pointer(pointer) => Some(pointer),
            _ => None,
        }
    }

    /// The box whose variable an echo stands for, as far as it is said.
    fn next_echoed(&self, id: ItemId) -> Option<ItemId> {
        match &**self.setup(id)? {
            Setup::Echo(echo) => echo.made_there(),
            _ => None,
        }
    }

    /// The variable an echo stands for. One that comes back to itself, which no form lets through, stands for none.
    pub(super) fn echoed(&self, id: ItemId) -> Option<&Variable> {
        let Setup::Echo(echo) = &**self.setup(id)? else {
            return None;
        };
        let mut others = std::iter::successors(Some(id), |&id| self.next_echoed(id));
        let has_an_end = others.nth(self.boxes.len().saturating_add(1)).is_none();
        echo.of.as_ref().filter(|_| has_an_end)
    }

    /// What an echo is for.
    fn sort_of_echo(&self, id: ItemId) -> Option<Holder> {
        match &**self.setup(id)? {
            Setup::Echo(echo) => Some(echo.made.of),
            _ => None,
        }
    }

    /// The box in the room whose variable an echo stands for, if there is one.
    pub(super) fn echoed_box(&self, id: ItemId) -> Option<ItemId> {
        let Variable::Made(there) = self.echoed(id)? else {
            return None;
        };
        self.setup(*there).map(|_| *there)
    }

    /// The variable of a box that a trigger waits for besides the one it is set to, for that is an echo of it.
    pub(in crate::room::wired) fn echoed_by(&self, watch: &VariableWatch) -> Option<ItemId> {
        let Some(Variable::Made(id)) = watch.variable else {
            return None;
        };
        match self.echoed(id)? {
            Variable::Made(there) if watch.holder != Holder::Context => Some(*there),
            _ => None,
        }
    }
}

/// The number something has. A room has all of its variables from the beginning, and so they are nothing where nobody has set
/// them.
fn number_there(keeper: Keeper, held: Option<Held>) -> Option<i32> {
    let otherwise = (keeper == Keeper::Room).then_some(0);
    held.map_or(otherwise, |held| Some(held.number.unwrap_or_default()))
}

impl<C: Client> Room<C> {
    /// What is known of the variable of an echo. One whose own is not there any more is taken for a number nobody can set, and
    /// so is one that goes with an occasion and that a box makes, for which there are no echoes.
    pub(super) fn known_by_echo(&self, id: ItemId, holder: Holder) -> Known {
        let missing = Known {
            has_number: true,
            is_fixed: true,
        };
        match self.wired.echoed(id) {
            Some(Variable::Made(_)) if holder == Holder::Context => missing,
            Some(Variable::Made(there)) => self.known(*there, holder).unwrap_or(missing),
            Some(Variable::BuiltIn(name)) => Known {
                is_fixed: !matches!(holder, Holder::User | Holder::Furni) || !holder.can_set(name),
                ..missing
            },
            None => missing,
        }
    }

    /// What it is for something, if that has the one it stands for. What the room has it has for everything there.
    pub(super) fn kept_by_echo(&self, (keeper, id): Place) -> Option<Held> {
        let keeper = match self.wired.sort_of_echo(id)? {
            Holder::Room => Keeper::Room,
            holder if holder == keeper.holder() => keeper,
            _ => return None,
        };
        let there = match self.wired.echoed(id)? {
            Variable::BuiltIn(name) => {
                let number = Some(self.lasting_fact(keeper, name)?);
                return Some(Held {
                    number,
                    ..Held::default()
                });
            }
            Variable::Made(there) => *there,
        };
        let is_the_rooms = || {
            let maker = self.wired.own_maker(there, Holder::Room);
            (keeper == Keeper::Room && maker.is_some()).then(Held::default)
        };
        let held = self.kept((keeper, there)).or_else(is_the_rooms)?;
        Some(Held {
            number: held.number.or(Some(0)),
            ..held
        })
    }

    /// Gives something the variable an echo stands for, and says whether that did anything.
    pub(super) fn assign_by_echo(
        &mut self,
        place: Place,
        number: Option<i32>,
        replaces: bool,
    ) -> bool {
        let (keeper, id) = place;
        let known = self.known_by_echo(id, keeper.holder());
        let before = self.kept_by_echo(place);
        let is_somebody = matches!(keeper, Keeper::Somebody(_));
        let is_full = is_somebody && before.is_none() && self.has_too_many(keeper);
        if known.is_fixed {
            return false;
        }
        if is_full {
            self.note_full(keeper, id);
            return false;
        }
        let number = number.filter(|_| known.has_number);
        let is_done = match self.wired.echoed(id).cloned() {
            Some(Variable::Made(there)) if keeper == Keeper::Room => {
                self.set((keeper, there), number.unwrap_or_default())
            }
            Some(Variable::Made(there)) => self.assign((keeper, there), number, replaces),
            Some(Variable::BuiltIn(name)) => {
                number.is_some_and(|number| self.set_by_name(keeper, &name, number))
            }
            None => false,
        };
        let is_same = || {
            let held = before.filter(|_| known.has_number && replaces);
            held.is_some_and(|held| held.number == number)
        };
        if is_done || is_same() {
            self.tell_of_echo(place, before);
        }
        is_done
    }

    /// Sets the number of the one it stands for, and says whether that is another now.
    pub(super) fn set_by_echo(&mut self, place: Place, number: i32) -> bool {
        let (keeper, id) = place;
        if !self.known_by_echo(id, keeper.holder()).is_set() {
            return false;
        }
        let before = self.kept_by_echo(place);
        let is_done = match self.wired.echoed(id).cloned() {
            Some(Variable::Made(there)) => self.set((keeper, there), number),
            Some(Variable::BuiltIn(name)) => self.set_by_name(keeper, &name, number),
            None => false,
        };
        let is_same = || number_there(keeper, before) == Some(number);
        if is_done || is_same() {
            self.tell_of_echo(place, before);
        }
        is_done
    }

    /// Takes the one it stands for from something. Nothing can be taken that is there by itself or worked out of another.
    pub(super) fn withdraw_by_echo(&mut self, place: Place) -> bool {
        let (keeper, id) = place;
        let is_fixed = self.known_by_echo(id, keeper.holder()).is_fixed;
        let there = self.wired.echoed(id).cloned();
        let Some(Variable::Made(there)) = there.filter(|_| !is_fixed) else {
            return false;
        };
        let before = self.kept_by_echo(place);
        let is_done = self.withdraw((keeper, there));
        if is_done {
            self.tell_of_echo(place, before);
        }
        is_done
    }

    /// Sets one that is there by itself. It is not the effect that does so, so nothing beside that says how.
    fn set_by_name(&mut self, keeper: Keeper, name: &str, number: i32) -> bool {
        self.set_fact(Target::Lasting(keeper), name, number, &Manner::by_itself())
    }

    /// Has the triggers go off that wait for an echo, once those have that wait for the variable itself.
    fn tell_of_echo(&mut self, place: Place, before: Option<Held>) {
        let was = number_there(place.0, before);
        let is = number_there(place.0, self.kept_by_echo(place));
        let is_giving = self.is_giving(place.0);
        if let Some(became) = became(was.map(Some), is.map(Some), is_giving) {
            self.tell_of(place, became, (was, is));
        }
    }

    /// The variable a pointer stands for just then, if it is one that is there and of the sort it is for. Anything else
    /// stands for itself.
    fn pointed_variable(&self, variable: ItemId, scene: &Scene) -> Option<ItemId> {
        let Some(pointer) = self.wired.pointer(variable) else {
            return Some(variable);
        };
        let by = pointer.by?;
        let known = self.known(by, Holder::Context)?;
        if !known.has_number || self.wired.stands_for_another(by) {
            return None;
        }
        let number = self.held(Target::Occasion, by, scene)?.number?;
        // It may be the number clients know something on loan by.
        let there = self.ground.arrangement.known(ItemId::new(number));
        let is_there = number > 0 && self.wired.pointer(there).is_none();
        let is_known = is_there && self.known(there, pointer.made.of).is_some();
        is_known.then_some(there)
    }

    /// What a box is about once every pointer is what it stands for. It is about no variable if that is nothing.
    pub(super) fn pointed<'s>(&self, what: &'s Subject, scene: &Scene) -> Cow<'s, Subject> {
        let there = what.made().map(|id| self.pointed_variable(id, scene));
        match there {
            Some(there) if there != what.made() => Cow::Owned(Subject {
                variable: there.map(Variable::Made),
                ..what.clone()
            }),
            _ => Cow::Borrowed(what),
        }
    }

    /// The same of what goes with it.
    pub(super) fn pointed_number<'s>(&self, by: &'s Operand, scene: &Scene) -> Cow<'s, Operand> {
        match self.pointed(&by.what, scene) {
            Cow::Owned(what) => Cow::Owned(Operand { what, ..by.clone() }),
            Cow::Borrowed(_) => Cow::Borrowed(by),
        }
    }

    /// The same of how old something has to be.
    pub(super) fn pointed_age<'s>(&self, age: &'s Age, scene: &Scene) -> Cow<'s, Age> {
        let what = self.pointed(&age.what, scene);
        let time = self.pointed_number(&age.time, scene);
        match (what, time) {
            (Cow::Borrowed(_), Cow::Borrowed(_)) => Cow::Borrowed(age),
            (what, time) => Cow::Owned(Age {
                what: what.into_owned(),
                time: time.into_owned(),
                ..age.clone()
            }),
        }
    }

    /// The variable a name is for just then, if that is any.
    pub(super) fn pointed_name<'s>(
        &self,
        variable: &'s Variable,
        scene: &Scene,
    ) -> Option<Cow<'s, Variable>> {
        let Variable::Made(id) = variable else {
            return Some(Cow::Borrowed(variable));
        };
        let there = self.pointed_variable(*id, scene)?;
        Some(if there == *id {
            Cow::Borrowed(variable)
        } else {
            Cow::Owned(Variable::Made(there))
        })
    }

    /// The same of what a selector finds.
    pub(super) fn pointed_having<'s>(&self, having: &'s Having, scene: &Scene) -> Cow<'s, Having> {
        let variable = having.variable.as_ref();
        let there = variable.and_then(|variable| self.pointed_name(variable, scene));
        let with = self.pointed_number(&having.with, scene);
        if there.as_deref() == variable && matches!(with, Cow::Borrowed(_)) {
            return Cow::Borrowed(having);
        }
        Cow::Owned(Having {
            variable: there.map(Cow::into_owned),
            with: with.into_owned(),
            ..having.clone()
        })
    }

    /// The same of what an effect does with variables. It is nothing where one goes by a pointer that does not wait: that
    /// stands for something only once the effect goes off later.
    pub(super) fn pointed_deed<'d>(
        &self,
        effect: ItemId,
        deed: &'d Deed,
        scene: &Scene,
    ) -> Option<Cow<'d, Deed>> {
        let (what, by) = match deed {
            Deed::Give { what, number, .. } => (what, Some(number)),
            Deed::Take(what) => (what, None),
            Deed::Change {
                what,
                operation,
                by,
            } => (what, (!operation.is_alone()).then_some(by)),
            _ => return Some(Cow::Borrowed(deed)),
        };
        let is_pointer = |id| self.wired.pointer(id).is_some();
        let is_about_one = what.made().is_some_and(is_pointer);
        let goes_by_one = by.and_then(Operand::made).is_some_and(is_pointer);
        if !is_about_one && !goes_by_one {
            return Some(Cow::Borrowed(deed));
        }
        let waits = match self.wired.setup(effect).map(|setup| &**setup) {
            Some(Setup::Effect(effect)) => effect.delay.number() != 0,
            _ => false,
        };
        waits.then(|| {
            let mut deed = deed.clone();
            if let Deed::Give {
                what, number: by, ..
            }
            | Deed::Change { what, by, .. } = &mut deed
            {
                *what = self.pointed(what, scene).into_owned();
                *by = self.pointed_number(by, scene).into_owned();
            } else if let Deed::Take(what) = &mut deed {
                *what = self.pointed(what, scene).into_owned();
            }
            Cow::Owned(deed)
        })
    }
}
