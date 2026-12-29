//! Overviews triggers what has become of a variable, and of all that is worked out of it.

use super::changes::Sign;
use super::known::WorkedOut;
use super::{Held, Keeper, Place, Varied};
use crate::furniture::ItemId;
use crate::furniture::wired::{Holder, Moments, Part, Variable};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::event::{Cause, Event};

/// What something had of a variable, or has: nothing at all, or a number or none.
type Had = Option<Option<i32>>;

/// What has become of a variable that is a number, if triggers are to hear of it.
///
/// Whatever an effect gives something counts as new to it, even if it had it, unless it is what it was
/// anyway.
pub(super) fn became(before: Had, after: Had, is_giving: bool) -> Option<Moments> {
    let (before, after) = match (before, after) {
        (None, None) => return None,
        (None, Some(_)) => return Some(Moments::GOT),
        (Some(_), None) => return Some(Moments::LOST),
        (Some(before), Some(after)) => (before, after),
    };
    if before == after {
        return (!is_giving).then_some(Moments::SAME);
    }
    // Nothing is not the same as zero, and yet no less than it.
    let way = if after.unwrap_or_default() > before.unwrap_or_default() {
        Moments::RAISED
    } else {
        Moments::LOWERED
    };
    Some(if is_giving {
        way.and(Moments::GOT)
    } else {
        way
    })
}

impl<C: Client> Room<C> {
    /// Has the triggers go off that wait for what has become of a variable: first those that wait for the variable
    /// itself, and then those that wait for what is worked out of it.
    ///
    /// Everything that is done to a variable because something has been given one counts as giving as well.
    /// `changed` is when it had changed last before that.
    pub(super) fn tell_triggers(
        &mut self,
        place: Place,
        before: Option<Held>,
        after: Option<Held>,
        changed: i32,
    ) {
        let (keeper, variable) = place;
        let maker = self.wired.maker(variable, keeper.holder());
        let has_number = maker.is_some_and(|maker| maker.has_value);
        let is_giving = self.is_giving(keeper);
        let number = |held: Option<Held>| held.map(|held| held.number.unwrap_or_default());
        let (was, is) = (number(before), number(after));
        let became = if has_number || was.is_none() || is.is_none() {
            became(was.map(Some), is.map(Some), is_giving)
        } else {
            None
        };
        if let Some(became) = became {
            self.tell_of(place, became, (was, is));
            self.tell_of_levels(place, became, (was, is));
            self.tell_other_rooms(place, became, (was, is));
        }
        if self.wired.waits_for(Cause::Varied) {
            self.tell_of_parts(place, (before, after), changed);
        }
    }

    /// Whether something is just being given a variable. The room has always had its own.
    pub(super) fn is_giving(&self, keeper: Keeper) -> bool {
        self.wired.values.is_giving && keeper != Keeper::Room
    }

    pub(super) fn tell_of(
        &mut self,
        (keeper, variable): Place,
        became: Moments,
        (before, after): (Option<i32>, Option<i32>),
    ) {
        if !self.wired.waits_for(Cause::Varied) {
            return;
        }
        let varied = Varied {
            table: None,
            variable: Variable::Made(variable),
            holder: keeper.holder(),
            became,
            numbers: (before.unwrap_or_default(), after.unwrap_or_default()),
            origin: self.wired.values.origin(),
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

    /// The same of what levels make of a number, where it is not what it was. The emulator tells of these with the
    /// variable, and then once more with all that is worked out of it.
    pub(super) fn tell_of_levels(
        &mut self,
        (keeper, variable): Place,
        became: Moments,
        (before, after): (Option<i32>, Option<i32>),
    ) {
        if !self.wired.waits_for(Cause::Varied) {
            return;
        }
        let holder = keeper.holder();
        let is_the_rooms = holder == Holder::Room;
        let before = before.unwrap_or_default();
        let before = (is_the_rooms || !became.has(Moments::GOT)).then_some(before);
        let after = after.unwrap_or_default();
        let after = (is_the_rooms || !became.has(Moments::LOST)).then_some(after);

        let maker = self.wired.maker(variable, holder);
        let has_number = maker.is_some_and(|maker| maker.has_value);
        let zone = &self.settings.wired.zone;
        let value = |part: Part<'_>, number: Option<i32>| {
            let held = Held {
                number: Some(number?),
                ..Held::default()
            };
            part.value(&held, zone)
        };
        let trimmings = self.trimmings(variable);
        let parts = trimmings.levels(variable, holder, has_number).into_iter();
        let varied = parts.map(|(id, part)| (id, value(part, before), value(part, after)));
        let varied: Vec<_> = varied
            .filter(|(_, before, after)| before != after)
            .collect();
        for (id, before, after) in varied {
            let way = match Sign::of(before.unwrap_or_default(), after.unwrap_or_default()) {
                Sign::Raised => Moments::RAISED,
                Sign::Lowered => Moments::LOWERED,
                _ => Moments::SAME,
            };
            let became = match (before, after) {
                (None, _) if !is_the_rooms => way.and(Moments::GOT),
                (_, None) if !is_the_rooms => way.and(Moments::LOST),
                _ => way,
            };
            self.tell_of((keeper, id), became, (before, after));
        }
    }

    /// The same of all that is worked out of a variable, whether that has changed or not.
    fn tell_of_parts(
        &mut self,
        place: Place,
        (before, after): (Option<Held>, Option<Held>),
        changed: i32,
    ) {
        let (keeper, variable) = place;
        let holder = keeper.holder();
        let Some(maker) = self.wired.maker(variable, holder) else {
            return;
        };
        let trimmings = self.trimmings(variable);
        let parts = trimmings.parts(variable, holder, maker.has_value, &maker.name);
        let parts: Vec<ItemId> = parts.into_iter().map(|(id, ..)| id).collect();
        if parts.is_empty() {
            return;
        }
        let is_giving = self.is_giving(keeper);
        // What is a number is zero as long as nobody has set it.
        let otherwise = maker.has_value.then_some(0);
        let number = |held: Option<Held>| held.and_then(|held| held.number.or(otherwise));
        let is_changed = number(before) != number(after);
        // When it was got and changed is what is known now, also of what was before.
        let now = self.wired.values.get(place).copied().unwrap_or_default();
        let with = |held: Option<Held>, changed: i32| {
            held.map(|held| Held {
                number: held.number.or(otherwise),
                since: now.since,
                changed,
            })
        };
        let known = self.wired.values.get(place).is_some();
        let changed = if is_changed && known {
            changed
        } else {
            now.changed
        };
        let before = with(before, changed);
        let after = with(after, now.changed);
        for id in parts {
            let Some(WorkedOut { part, .. }) = self.worked_out(id, holder) else {
                continue;
            };
            let zone = &self.settings.wired.zone;
            let value = |held: Option<Held>| {
                let value = held.map(|held| part.value(&held, zone));
                value.filter(|value| value.is_some() || !part.is_a_sign() || keeper == Keeper::Room)
            };
            let (was, is) = (value(before), value(after));
            if let Some(became) = became(was, is, is_giving) {
                self.tell_of((keeper, id), became, (was.flatten(), is.flatten()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Moments, became};

    #[test]
    fn what_is_given_anew_counts_as_got_unless_it_is_the_same() {
        let one = Some(Some(1));
        let two = Some(Some(2));
        assert_eq!(became(one, two, false), Some(Moments::RAISED));
        let given = Moments::RAISED.and(Moments::GOT);
        assert_eq!(became(one, two, true), Some(given));
        assert_eq!(became(one, one, false), Some(Moments::SAME));
        assert_eq!(became(one, one, true), None);
        assert_eq!(became(None, one, true), Some(Moments::GOT));
        assert_eq!(became(one, None, false), Some(Moments::LOST));
    }

    #[test]
    fn nothing_is_not_the_same_as_zero() {
        let zero = Some(Some(0));
        assert_eq!(became(Some(None), zero, false), Some(Moments::LOWERED));
        assert_eq!(became(Some(None), Some(None), false), Some(Moments::SAME));
    }
}
