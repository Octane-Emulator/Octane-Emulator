//! The form of extras that show what a variable is beside whoever has it.

use super::{Fault, Reading, Terms};
use crate::furniture::ItemId;
use crate::furniture::wired::gauge::{Audience, Bound, Gauge, Looks, Showing};
use crate::furniture::wired::kind::GaugeKind;
use crate::furniture::wired::setup::{Extra, Setup};
use crate::furniture::wired::variable::{Holder, Variable};

/// How many numbers there were on the form of clients before this one.
const NUMBERS_BEFORE: usize = 16;

/// The number of a whole room among those that have variables.
const ROOM: i32 = -10;

impl Reading<'_> {
    /// How a variable is to be shown, and to whom.
    pub(super) fn gauge(
        &self,
        kind: GaugeKind,
        before: &Setup,
        terms: &Terms<'_>,
    ) -> Result<Gauge, Fault> {
        let before = match before {
            Setup::Extra(Extra::Gauge(before)) if before.kind == kind => (**before).clone(),
            _ => Gauge::unset(kind),
        };
        let typed: Vec<&str> = self.form.text.split('\t').collect();
        let typed = |index: usize| {
            let typed = typed.get(index).copied().unwrap_or_default();
            typed.trim_matches(|character| character <= ' ')
        };
        let is_before = self.form.numbers.len() == NUMBERS_BEFORE;
        let is_typed = is_before || (0..3).any(|index| !typed(index).is_empty());
        let chosen = [0, 1, 2].map(|index| {
            if is_typed {
                let number = typed(index).strip_prefix("custom:")?.parse().ok();
                number.filter(|&number| number > 0).map(ItemId::new)
            } else {
                let sent = self.form.variables.get(index)?;
                match Variable::sent(sent)? {
                    Variable::Made(id) => Some(id),
                    Variable::BuiltIn(_) => None,
                }
            }
        });
        let icon = typed(3).to_owned();
        let gauge = if is_before {
            self.gauge_as_before(before, chosen)
        } else {
            self.gauge_as_sent(kind, chosen)
        };
        let is_empty = gauge.has_bounds() && gauge.most.number <= gauge.least.number;
        // Clients before this one were told of what is wrong the other way round.
        let has_pointer = chosen.into_iter().flatten().any(|id| terms.is_pointer(id));
        let faults = [
            (is_empty, Fault::Range),
            (has_pointer, Fault::NotOutOfStacks),
        ];
        let [first, second] = faults;
        let faults = if is_before {
            [second, first]
        } else {
            [first, second]
        };
        if let Some((_, fault)) = faults.into_iter().find(|(is_so, _)| *is_so) {
            return Err(fault);
        }
        Ok(Gauge { icon, ..gauge }.settled())
    }

    /// The form as this client sends it.
    fn gauge_as_sent(&self, kind: GaugeKind, chosen: [Option<ItemId>; 3]) -> Gauge {
        let number = |index: usize, otherwise: i32| self.number(index).unwrap_or(otherwise);
        let long = |index: usize, otherwise: i32| match self.number(index + 1) {
            Some(_) => self.whole(index),
            None => otherwise,
        };
        let usual = Gauge::unset(kind);
        let [least, most, admits] = chosen;
        let bound = |at: usize, of: usize, number: i32, variable| Bound {
            number,
            is_variable: self.is_ticked(at),
            is_of_room: self.number(of).or(self.number(0)) == Some(ROOM),
            variable,
        };
        Gauge {
            kind,
            of: if self.number(0) == Some(Holder::Furni.on_the_wire()) {
                Holder::Furni
            } else {
                Holder::User
            },
            audience: Audience::of(number(1, usual.audience.number())),
            admits: (admits, long(18, 0)),
            showing: Showing::of(number(2, 0)),
            moments: number(3, 0),
            is_pointed_at: self.is_ticked(4),
            time: number(5, usual.time),
            looks: Looks {
                style: number(6, usual.looks.style),
                color: number(7, usual.looks.color),
                width: number(8, usual.looks.width),
                painter: number(9, 0),
                segments: number(20, 0),
                special: number(21, 0),
            },
            least: bound(14, 16, long(10, 0), least),
            most: bound(15, 17, long(12, usual.most.number), most),
            order: number(22, 0),
            icon: String::new(),
        }
    }

    /// The form as clients before this one have sent it. What was not on it stays as it was `before`.
    fn gauge_as_before(&self, before: Gauge, chosen: [Option<ItemId>; 3]) -> Gauge {
        let number = |index: usize| self.number(index).unwrap_or_default();
        let [least, most, admits] = chosen;
        let bound = |at: usize, of: usize, index: usize, variable| Bound {
            number: number(index),
            is_variable: self.is_ticked(at),
            is_of_room: self.is_ticked(of),
            variable,
        };
        Gauge {
            of: if self.is_ticked(0) {
                Holder::Furni
            } else {
                Holder::User
            },
            audience: Audience::of(number(1)),
            admits: (admits, number(14)),
            showing: Showing::of(number(2)),
            moments: Gauge::USUAL_MOMENTS,
            time: number(3),
            looks: Looks {
                style: number(4),
                color: number(5),
                width: number(6),
                segments: number(7),
                special: number(15),
                ..before.looks
            },
            least: bound(10, 12, 8, least),
            most: bound(11, 13, 9, most),
            ..before
        }
    }
}
