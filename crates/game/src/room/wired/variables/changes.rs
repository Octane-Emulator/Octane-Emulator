//! Variables being given, taken and changed, and the triggers that wait for it.

use super::folds::Fold;
use super::known::{Known, WorkedOut};
use super::reading::{Pairing, References, Target};
use super::{Held, Keeper, Place, VariableEntry, Varied};
use crate::furniture::wired::{Deed, Holder, Moments, Operand, Operation, Subject, Variable};
use crate::furniture::{ItemId, Rule};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::event::{Cause, Event, Who};
use crate::room::wired::stack::Scene;

/// What a box that makes a variable shows when something has become of it.
///
/// Each but the first has two pictures, the second of which it shows if it shows the first already.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Sign {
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
    pub(super) fn of(before: i32, after: i32) -> Self {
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
    /// Does what an effect does with a variable. Says whether it could begin.
    pub(in crate::room::wired) fn deal_with_variables(
        &mut self,
        scene: &Scene,
        effect: ItemId,
        deed: &Deed,
    ) -> bool {
        let Some(deed) = self.pointed_deed(effect, deed, scene) else {
            return true;
        };
        let deed = &*deed;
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
            return true;
        }
        if let Deed::Take(what) | Deed::Change { what, .. } = deed
            && self.layout_of(what).is_some()
        {
            match deed {
                Deed::Change { operation, by, .. } => {
                    self.change_cells(scene, what, *operation, by);
                }
                _ if what.holder != Holder::Room => self.take_table(scene, what),
                _ => {}
            }
            return true;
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
            Deed::Tabulate(upkeep) => return self.keep_up(scene, effect, upkeep),
            _ => {}
        }
        true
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
        if self.layout_of(what).is_some() {
            self.give_table(scene, what, replaces);
            return;
        }
        let Some(Known {
            has_number: has_value,
            is_fixed: false,
        }) = self.known(variable, what.holder)
        else {
            return;
        };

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
        self.known(variable, Holder::Furni)?;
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
                table: None,
                variable: Variable::Made(variable),
                holder: Holder::Context,
                became: Moments::LOST,
                numbers: (before.and_then(|held| held.number).unwrap_or_default(), 0),
                origin: self.wired.values.origin(),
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
        let known = self.known(variable, what.holder);
        if !known.is_some_and(Known::is_set) {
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
                    None => {
                        self.set((keeper, variable), after);
                    }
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
        // They are looked for even if they make no difference, so that it is told if there are none.
        let mut references = self.references(what, by, scene);
        if operation.is_alone() {
            return Some(References::Fixed(0));
        }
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
            let held = self.kept(place);
            let number = held.and_then(|held| held.number).unwrap_or_default();
            let number = steps
                .into_iter()
                .fold(number, |number, (operation, other)| {
                    self.reckon(number, operation, other)
                });
            self.set(place, number);
        }
    }

    /// Gives something a variable, and says whether it did. It only gets one anew if that is wanted. What is
    /// worked out of another cannot be given, but it is set if it is there.
    pub(super) fn assign(&mut self, place: Place, number: Option<i32>, replaces: bool) -> bool {
        if let Some(part) = self.part_at(place) {
            return replaces && number.is_some_and(|number| self.set_part(part, number));
        }
        if self.wired.is_echo(place.1) {
            return self.assign_by_echo(place, number, replaces);
        }
        if self.wired.is_pursuit(place.1) {
            return self.assign_pursuit(place, number, replaces);
        }
        let before = self.kept_today(place);
        if before.is_some() && !replaces {
            return false;
        }
        if before.is_none() && self.has_too_many(place.0) {
            self.note_full(place.0, place.1);
            return false;
        }
        if !self.may_write(place) {
            return false;
        }
        let now = self.wired.seconds();
        let held = Held {
            number,
            since: now,
            changed: now,
        };
        self.write(place, held);
        self.tell_triggers(place, before, Some(held), now);
        true
    }

    /// Whether pieces of furniture can have a variable, and with a number if they can.
    pub(in crate::room::wired) fn has_number_for_furni(&self, variable: ItemId) -> Option<bool> {
        Some(self.known(variable, Holder::Furni)?.has_number)
    }

    /// Gives a piece of furniture a variable that has just come to be there.
    pub(in crate::room::wired) fn give_piece(
        &mut self,
        id: ItemId,
        variable: ItemId,
        number: Option<i32>,
    ) {
        self.assign((Keeper::Piece(id), variable), number, true);
    }

    /// Whether something has as many variables as it can. Those of other rooms are not counted here.
    pub(super) fn has_too_many(&self, keeper: Keeper) -> bool {
        let is_own = |id| self.wired.reference(id).is_none();
        self.wired.values.count(keeper, is_own) >= self.settings.wired.held
    }

    /// A variable at some place that is worked out of another, and where that is.
    fn part_at(&self, (keeper, variable): Place) -> Option<(Place, ItemId)> {
        let WorkedOut { of, .. } = self.worked_out(variable, keeper.holder())?;
        Some(((keeper, of), variable))
    }

    /// Sets what is worked out of a variable, which changes that. Says whether it did.
    fn set_part(&mut self, (whole, part): (Place, ItemId), number: i32) -> bool {
        let (keeper, _) = whole;
        let held = self.kept_today(whole);
        let held = held.or_else(|| (keeper == Keeper::Room).then(Held::default));
        let zone = &self.settings.wired.zone;
        let is_worked_out = self.worked_out(part, keeper.holder());
        let number = held.zip(is_worked_out).and_then(|(held, worked_out)| {
            let before = held.number.unwrap_or_default();
            worked_out.part.whole(before, number, zone)
        });
        number.is_some_and(|number| self.set(whole, number))
    }

    /// Sets the number of a variable that something has, and says whether it was another. The room has all of
    /// its own, if only from now on.
    pub(super) fn set(&mut self, place: Place, number: i32) -> bool {
        if let Some(part) = self.part_at(place) {
            return self.set_part(part, number);
        }
        if self.wired.is_echo(place.1) {
            return self.set_by_echo(place, number);
        }
        if self.wired.is_pursuit(place.1) {
            return self.set_pursuit(place, number);
        }
        let before = self.kept_today(place);
        let before = before.or_else(|| {
            let is_the_rooms = place.0 == Keeper::Room;
            is_the_rooms.then(Held::default)
        });
        let maker = self.wired.maker(place.1, place.0.holder());
        let Some(before) = before.filter(|_| maker.is_some_and(|maker| maker.has_value)) else {
            return false;
        };
        let is_new = self.wired.values.get(place).is_none();
        let mut held = before;
        let is_changed = before.number != Some(number) || is_new;
        if is_changed && !self.may_write(place) {
            return false;
        }
        if is_changed {
            held = Held {
                number: Some(number),
                changed: self.wired.seconds(),
                ..before
            };
            self.write(place, held);
        }
        let changed = if is_new { held.changed } else { before.changed };
        self.tell_triggers(place, Some(before), Some(held), changed);
        is_changed
    }

    /// Takes a variable from something, and says whether it had it.
    pub(super) fn withdraw(&mut self, place: Place) -> bool {
        if self.wired.is_echo(place.1) {
            return self.withdraw_by_echo(place);
        }
        // What somebody has begun they have begun.
        if self.wired.is_pursuit(place.1) {
            return false;
        }
        if !self.may_write(place) {
            return false;
        }
        let Some(before) = self.kept_today(place) else {
            return false;
        };
        self.wired.values.take(place);
        if self.wired.is_kept(place.1, place.0.holder()) {
            self.note(VariableEntry::Lost(place.0, place.1));
        }
        if place.0 == Keeper::Room {
            // The room has all of its own, and those are nothing where nobody has set them.
            let nothing = Some(Held::default());
            self.tell_triggers(place, Some(before), nothing, before.changed);
        } else {
            self.tell_triggers(place, Some(before), None, 0);
        }
        true
    }

    /// Has something have a variable, and that written down if it is for good. No trigger hears of it.
    pub(super) fn write(&mut self, place: Place, held: Held) {
        self.wired.values.put(place, held);
        if self.wired.is_kept(place.1, place.0.holder()) {
            self.note(VariableEntry::Kept(place.0, place.1, held));
        }
    }

    /// Sees to something in the middle of what it comes of, and not when that is done.
    ///
    /// What the effects of a stack come to together once time has had them go off counts as done by whoever it is done
    /// to, who may not do more than so much. Says whether it is seen to at all.
    pub(in crate::room::wired) fn interject(&mut self, event: &Event) -> bool {
        if !self.wired.waits_for(event.cause) || self.rules(Rule::WiredStop) {
            return false;
        }
        let wired = &mut self.wired;
        wired.come_to_cycle();
        if let Some(Who::Visitor(visit)) = event.who
            && wired.is_prompt
            && wired.acting.is_none()
            && !wired
                .meter
                .admits_person((visit, event.cause), wired.clock.now())
        {
            return false;
        }
        if !self.admits(event) {
            return false;
        }
        let (nesting, deepest) = (self.wired.nesting, self.wired.monitor.rules().depth);
        if nesting >= deepest {
            self.note_depth(nesting + 1, deepest, event.cause.name());
            return false;
        }
        let wired = &mut self.wired;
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
        true
    }

    /// Has the box that makes a variable show what has become of it, and the extras that lie with it flash. If it is one
    /// that another box makes by one more name, that shows it, and this one only lights up.
    pub(super) fn show_sign(&mut self, variable: ItemId, sign: Sign) {
        if let Some(there) = self.wired.echoed_box(variable) {
            self.flash(variable);
            self.show_sign(there, sign);
            return;
        }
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
