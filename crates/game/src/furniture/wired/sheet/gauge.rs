//! What is on the form of extras that show what a variable is beside whoever has it.

use super::Sheet;
use crate::furniture::wired::gauge::{Bound, Gauge};
use crate::furniture::wired::variable::{Holder, Variable};

/// The two halves of a number.
const fn halves(number: i32) -> [i32; 2] {
    [if number < 0 { -1 } else { 0 }, number]
}

impl Sheet {
    pub(super) fn of_gauge(gauge: &Gauge) -> Self {
        let chosen = gauge.chosen();
        let typed = chosen.each_ref().map(|chosen| {
            let chosen = chosen.as_ref();
            chosen.map_or_else(String::new, |(_, variable)| variable.to_string())
        });
        let sent = chosen.each_ref().map(|chosen| {
            chosen
                .as_ref()
                .map(|(holder, variable)| (*holder, variable))
        });
        let holder = gauge.of.on_the_wire();
        let of = |bound: &Bound| {
            if bound.is_of_room {
                Holder::Room.on_the_wire()
            } else {
                holder
            }
        };
        let looks = gauge.looks;
        let mut numbers = vec![
            holder,
            gauge.audience.number(),
            gauge.showing.number(),
            gauge.moments,
            gauge.is_pointed_at.into(),
            gauge.time,
            looks.style,
            looks.color,
            looks.width,
            looks.painter,
        ];
        numbers.extend(halves(gauge.least.number));
        numbers.extend(halves(gauge.most.number));
        numbers.extend([
            gauge.least.is_variable.into(),
            gauge.most.is_variable.into(),
            of(&gauge.least),
            of(&gauge.most),
        ]);
        numbers.extend(halves(gauge.admits.1));
        numbers.extend([looks.segments, looks.special, gauge.order]);
        Self {
            variables: Variable::list(&sent),
            ..Self::written(&format!("{}\t{}", typed.join("\t"), gauge.icon))
        }
        .and(&numbers)
    }
}
