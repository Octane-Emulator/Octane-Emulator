//! Variables being given, taken and changed, and the triggers that wait for it.

use super::folds::Fold;
use super::reading::{Pairing, References, Target};
use super::{Held, Keeper, MOST_HELD, Place, VariableEntry, Varied};
use crate::furniture::ItemId;
use crate::furniture::wired::{Deed, Holder, Moments, Operand, Operation, Subject, Variable};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::event::{Cause, Event};
use crate::room::wired::stack::Scene;

/// How deep one thing may be in the middle of another that it comes of.
const DEEPEST: u32 = 10;

/// What a box that makes a variable shows when something has become of it.
///
/// Each but the first has two pictures, the second of which it shows if it shows the first already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Sign {
    /// The number is set, and is what it was.
    Same,
    /// It is less than it was.
    Lowered,
    /// It is greater.
    Raised,
    /// It was given to something.
    Given,
    /// It was taken from something.
    Taken,
}

impl Sign {
    /// What has become of a number.
    fn of(before: i32, after: i32) -> Self {
        match after.cmp(&before) {
            std::cmp::Ordering::Less => Self::Lowered,
            std::cmp::Ordering::Equal => Self::Same,
            std::cmp::Ordering::Greater => Self::Raised,
        }
    }

    /// The state the box is in then, if it was in this one.
    fn after(self, state: &str) -> &'static str {
        let (first, second) = match self {
            Self::Same => ("0", "1"),
            Self::Raised => ("2", "3"),
            Self::Lowered => ("4", "5"),
            Self::Given => ("6", "7"),
            Self::Taken => ("8", "9"),
        };
        if state == first { second } else { first }
    }
}

impl<C: Client> Room<C> {
    /// Does what an effect does with a variable.
    pub(in crate::room::wired) fn deal_with_variables(
        &mut self,
        scene: &Scene,
        effect: ItemId,
        deed: &Deed,
    ) {
        if let Deed::Give { what, .. } | Deed::Take(what) | Deed::Change { what, .. } = deed
            && let Some(Variable::BuiltIn(name)) = &what.variable
        {
            match deed {
                Deed::Give {
                    number, replaces, ..
                } => self.give_fact(scene, effect, name, (what, number), *replaces),
                Deed::Change { operation, by, .. } => {
                    self.change_fact(scene, effect, name, what, (*operation, by));
                }
                _ => self.take_fact(scene, effect, name, what),
            }
            return;
        }
        match deed {
            Deed::Give {
                what,
                number,
                replaces,
            } => self.give_variable(scene, what, number, *replaces),
            Deed::Take(what) => self.take(scene, what),
            Deed::Change {
                what,
                operation,
                by,
            } => self.change(scene, what, *operation, by),
            _ => {}
        }
    }

    /// Gives a variable to whatever an effect is about.
    fn give_variable(&mut self, scene: &Scene, what: &Subject, number: &Operand, replaces: bool) {
        let Some(variable) = what.made().filter(|_| what.holder != Holder::Room) else {
            return;
        };
        let is_shared = number.is_variable && !number.is_own;
        let mut pairing = is_shared
            .then(|| self.pairing(what, number, scene))
            .flatten();
        let shared = self.first_number(number, what, scene);
        if is_shared && shared.is_none() {
            return;
        }
        let Some(maker) = self.wired.maker(variable, what.holder) else {
            return;
        };
        let has_value = maker.has_value;

        let mut is_given = false;
        for target in self.targets(what, scene) {
            let number = if !has_value {
                None
            } else if number.is_variable && number.is_own {
                let own = number.made();
                own.and_then(|own| self.number_had(target, own, scene))
            } else if let Some(pairing) = &mut pairing {
                let number = pairing.next(&mut self.chance);
                number.and_then(|number| i32::try_from(number).ok())
            } else {
                shared
            };
            if has_value && number.is_none() {
                continue;
            }
            is_given |= match target {
                Target::Occasion => {
                    let now = self.wired.seconds();
                    let held = Held {
                        number,
                        since: now,
                        changed: now,
                    };
                    self.wired
                        .scopes
                        .give(scene.scope, variable, held, replaces)
                }
                Target::Lasting(keeper) => {
                    let was_giving = std::mem::replace(&mut self.wired.values.is_giving, true);
                    let is_given = self.assign((keeper, variable), number, replaces);
                    self.wired.values.is_giving = was_giving;
                    is_given
                }
            };
        }
        if is_given {
            self.show_sign(variable, Sign::Given);
        }
    }

    /// The numbers furniture is given if more than one piece has the one it is to be given: any of them.
    fn pairing(&mut self, what: &Subject, by: &Operand, scene: &Scene) -> Option<Pairing> {
        let is_to_furniture = matches!(what.holder, Holder::Furni | Holder::Context);
        if !is_to_furniture || by.what.holder != Holder::Furni {
            return None;
        }
        let variable = by.made()?;
        self.wired.maker(variable, Holder::Furni)?;
        let of = Subject {
            holder: Holder::Furni,
            ..what.clone()
        };
        let targets = self.targets(&of, scene).into_iter();
        let numbers = targets.filter_map(|target| self.number_had(target, variable, scene));
        let numbers = numbers.map(i64::from);
        Pairing::new(numbers.collect(), &mut self.chance)
    }

    /// Takes a variable from whatever an effect is about. The room always has its own.
    fn take(&mut self, scene: &Scene, what: &Subject) {
        let Some(variable) = what.made().filter(|_| what.holder != Holder::Room) else {
            return;
        };
        if self.wired.maker(variable, what.holder).is_none() {
            return;
        }
        let mut is_taken = false;
        for target in self.targets(what, scene) {
            is_taken |= match target {
                Target::Occasion => self.leave_behind(variable, scene),
                Target::Lasting(keeper) => self.withdraw((keeper, variable)),
            };
        }
        if is_taken {
            self.show_sign(variable, Sign::Taken);
        }
    }

    /// Takes a variable from the stacks that go off, which triggers can wait for as well. They do not hear of
    /// anything else that becomes of one.
    fn leave_behind(&mut self, variable: ItemId, scene: &Scene) -> bool {
        let before = self.wired.scopes.get(scene.scope, variable).copied();
        let is_taken = self.wired.scopes.take(scene.scope, variable);
        if is_taken {
            let varied = Varied {
                variable: Variable::Made(variable),
                holder: Holder::Context,
                became: Moments::LOST,
                numbers: (before.and_then(|held| held.number).unwrap_or_default(), 0),
            };
            let event = Event::new(Cause::Varied, scene.event.who).by_wired();
            self.interject(&Event {
                varied: Some(varied),
                scope: scene.scope,
                ..event
            });
        }
        is_taken
    }

    /// Changes the number of a variable for whatever an effect is about.
    fn change(&mut self, scene: &Scene, what: &Subject, operation: Operation, by: &Operand) {
        let Some(variable) = what.made() else {
            return;
        };
        let maker = self.wired.maker(variable, what.holder);
        if !maker.is_some_and(|maker| maker.has_value) {
            return;
        }
        let mut references = self.references_for(what, operation, by, scene);

        let mut sign = None;
        for (index, target) in self.targets(what, scene).into_iter().enumerate() {
            let references = references.as_mut();
            let other = references.and_then(|all| all.number(target, index, &mut self.chance));
            let other = other.and_then(|other| i32::try_from(other).ok());
            let Some(other) = other else {
                continue;
            };
            let is_there =
                target != Target::Occasion || self.held(target, variable, scene).is_some();
            if !is_there {
                continue;
            }
            let held = self.held(target, variable, scene);
            let before = held.and_then(|held| held.number).unwrap_or_default();
            let after = self.reckon(before, operation, other);
            match target {
                Target::Occasion => {
                    let now = self.wired.seconds();
                    self.wired.scopes.set(scene.scope, variable, after, now);
                }
                Target::Lasting(keeper) => match self.wired.folds.last_mut() {
                    Some(fold) => fold.add((keeper, variable), (operation, other)),
                    None => self.set((keeper, variable), after),
                },
            }
            sign = sign.max(Some(Sign::of(before, after)));
        }
        if let Some(sign) = sign {
            self.show_sign(variable, sign);
        }
    }

    /// The numbers that go with what an effect does with those of others. Those of furniture are dealt out.
    pub(super) fn references_for(
        &mut self,
        what: &Subject,
        operation: Operation,
        by: &Operand,
        scene: &Scene,
    ) -> Option<References> {
        if operation.is_alone() {
            return Some(References::Fixed(0));
        }
        let mut references = self.references(what, by, scene);
        if let Some(References::Of { numbers, dealt, .. }) = &mut references
            && by.what.holder == Holder::Furni
        {
            let numbers = numbers.iter().map(|&(_, number)| number);
            *dealt = Pairing::new(numbers.collect(), &mut self.chance);
        }
        references
    }

    pub(super) fn reckon(&mut self, number: i32, operation: Operation, other: i32) -> i32 {
        operation.apply(number, other, |below| {
            let below = usize::try_from(below).unwrap_or(usize::MAX);
            i32::try_from(self.chance.below(below)).unwrap_or(i32::MAX)
        })
    }

    /// Does what the effects of a stack have wanted done with numbers. What comes of it is no more part of
    /// that stack.
    pub(in crate::room::wired) fn unfold(&mut self, fold: Fold) {
        for (place, steps) in fold.sorted() {
            let held = self.wired.values.get(place);
            let number = held.and_then(|held| held.number).unwrap_or_default();
            let number = steps
                .into_iter()
                .fold(number, |number, (operation, other)| {
                    self.reckon(number, operation, other)
                });
            self.set(place, number);
        }
    }

    /// Gives something a variable, and says whether it did. It only gets one anew if that is wanted.
    fn assign(&mut self, place: Place, number: Option<i32>, replaces: bool) -> bool {
        let before = self.wired.values.get(place).copied();
        let has_too_many = self.wired.values.count(place.0) >= MOST_HELD;
        if (before.is_some() && !replaces) || (before.is_none() && has_too_many) {
            return false;
        }
        let now = self.wired.seconds();
        let held = Held {
            number,
            since: now,
            changed: now,
        };
        self.write(place, held);
        self.tell_triggers(place, before, Some(held));
        true
    }

    /// Sets the number of a variable that something has. The room has all of its own, if only from now on.
    fn set(&mut self, place: Place, number: i32) {
        let before = self.wired.values.get(place).copied();
        let before = before.or_else(|| {
            let is_the_rooms = place.0 == Keeper::Room;
            is_the_rooms.then(Held::default)
        });
        let maker = self.wired.maker(place.1, place.0.holder());
        let Some(before) = before.filter(|_| maker.is_some_and(|maker| maker.has_value)) else {
            return;
        };
        let is_new = self.wired.values.get(place).is_none();
        let mut held = before;
        if before.number != Some(number) || is_new {
            held = Held {
                number: Some(number),
                changed: self.wired.seconds(),
                ..before
            };
            self.write(place, held);
        }
        self.tell_triggers(place, Some(before), Some(held));
    }

    /// Takes a variable from something, and says whether it had it.
    fn withdraw(&mut self, place: Place) -> bool {
        let Some(before) = self.wired.values.take(place) else {
            return false;
        };
        if self.wired.is_kept(place.1, place.0.holder()) {
            self.note(VariableEntry::Lost(place.0, place.1));
        }
        self.tell_triggers(place, Some(before), None);
        true
    }

    fn write(&mut self, place: Place, held: Held) {
        self.wired.values.put(place, held);
        if self.wired.is_kept(place.1, place.0.holder()) {
            self.note(VariableEntry::Kept(place.0, place.1, held));
        }
    }

    /// Has the triggers go off that wait for what has become of a variable.
    ///
    /// Whatever an effect gives something counts as new to it, even if it had it, unless it is what it was
    /// anyway. So does everything that is done to a variable because of that.
    fn tell_triggers(
        &mut self,
        (keeper, variable): Place,
        before: Option<Held>,
        after: Option<Held>,
    ) {
        let number = |held: Held| held.number.unwrap_or_default();
        let holder = keeper.holder();
        let maker = self.wired.maker(variable, holder);
        let has_value = maker.is_some_and(|maker| maker.has_value);
        let is_giving = self.wired.values.is_giving && keeper != Keeper::Room;
        let became = match (before, after) {
            (None, None) => return,
            (None, Some(_)) => Moments::GOT,
            (Some(_), None) => Moments::LOST,
            (Some(before), Some(after)) => {
                let (before, after) = (number(before), number(after));
                if is_giving && (!has_value || before == after) {
                    return;
                }
                let way = match Sign::of(before, after) {
                    Sign::Raised => Moments::RAISED,
                    Sign::Lowered => Moments::LOWERED,
                    _ => Moments::SAME,
                };
                match (has_value, is_giving) {
                    (true, true) => way.and(Moments::GOT),
                    (true, false) => way,
                    (false, _) => return,
                }
            }
        };
        let number = |held: Option<Held>| held.map_or(0, number);
        let varied = Varied {
            variable: Variable::Made(variable),
            holder,
            became,
            numbers: (number(before), number(after)),
        };
        let event = Event::new(Cause::Varied, self.who_is(keeper));
        let item = match keeper {
            Keeper::Piece(id) => Some(id),
            Keeper::Somebody(_) | Keeper::Room => None,
        };
        self.interject(&Event {
            varied: Some(varied),
            item,
            ..event
        });
    }

    /// Sees to something in the middle of what it comes of, and not when that is done.
    fn interject(&mut self, event: &Event) {
        if !self.wired.waits_for(event.cause) {
            return;
        }
        let wired = &mut self.wired;
        wired.meter.come_to(wired.clock.cycle());
        if !wired.meter.admits(event.cause, event.is_by_wired) || wired.nesting >= DEEPEST {
            return;
        }
        let chain = wired.chain;
        let is_prompt = std::mem::take(&mut wired.is_prompt);
        wired.nesting += 1;
        wired.news.open();
        if is_prompt {
            self.see_through(|room| {
                room.rouse(event);
            });
        } else {
            self.rouse(event);
        }
        self.publish();
        self.wired.nesting -= 1;
        self.wired.is_prompt = is_prompt;
        self.wired.chain = chain;
    }

    /// Has the box that makes a variable show what has become of it, and the extras that lie with it flash.
    fn show_sign(&mut self, variable: ItemId, sign: Sign) {
        self.light(variable, |state| sign.after(state));
        let arrangement = &self.ground.arrangement;
        let Some(lies) = arrangement.floor_item(variable) else {
            return;
        };
        let beside = arrangement.at(lies.position);
        let beside = beside.map(|item| item.item.id);
        let is_extra = |id: &ItemId| {
            let setup = self.wired.setup(*id);
            *id != variable && setup.is_some_and(|setup| setup.kind().family().is_extra())
        };
        let extras: Vec<ItemId> = beside.filter(is_extra).collect();
        for extra in extras {
            self.flash(extra);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Sign;

    #[test]
    fn a_sign_turns_between_two_pictures() {
        assert_eq!(Sign::Raised.after("0"), "2");
        assert_eq!(Sign::Raised.after("2"), "3");
        assert_eq!(Sign::Raised.after("3"), "2");
        assert_eq!(Sign::Same.after("0"), "1");
        assert_eq!(Sign::Same.after("2"), "0");
    }
}
