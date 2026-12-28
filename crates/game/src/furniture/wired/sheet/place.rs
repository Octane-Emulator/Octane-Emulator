//! What is on the forms of conditions about the time, and about where furniture is and how.

use super::Sheet;
use crate::furniture::wired::hours::{Timing, Zone};
use crate::furniture::wired::place::PlaceCheck;

impl Sheet {
    pub(super) fn of_timing(timing: &Timing) -> Self {
        let clocks = |zone: &Option<Zone>| {
            let name = zone.as_ref().map(|zone| zone.name.as_str());
            Self::written(name.unwrap_or_default())
        };
        match timing {
            Timing::Dates(range) => Self::default().and(&range.numbers()),
            Timing::Hours(hours) => {
                let parts = [hours.second, hours.minute, hours.hour];
                let ticks = parts.iter().map(|part| part.matters().into());
                let ends = parts.iter().flat_map(|part| part.ends());
                let numbers: Vec<i32> = ticks.chain(ends).collect();
                clocks(&hours.zone).and(&numbers)
            }
            Timing::Days(days) => {
                let ([day, last_day], [year, last_year]) = (days.day.ends(), days.year.ends());
                clocks(&days.zone).and(&[
                    days.day.matters().into(),
                    days.year.matters().into(),
                    days.weekdays.on_the_form(),
                    day,
                    last_day,
                    days.months.on_the_form(),
                    year,
                    last_year,
                ])
            }
        }
    }

    pub(super) fn of_place(check: &PlaceCheck) -> Self {
        match check {
            PlaceCheck::Near {
                picks,
                comparison,
                radius,
                quantifier,
            } => Self {
                text: radius.text(),
                ..Self::with(picks)
            }
            .and(&[comparison.number(), picks.source.number()])
            .for_all(*quantifier),
            PlaceCheck::Level { picks, quantifier } => Self::with(picks)
                .and(&[picks.source.number()])
                .for_all(*quantifier),
            PlaceCheck::High {
                picks,
                comparison,
                hundredths,
                quantifier,
            } => Self::with(picks)
                .and(&[(*hundredths).into(), comparison.number()])
                .for_all(*quantifier),
            PlaceCheck::Seen {
                picks,
                order,
                opacity,
            } => Self::with(picks).and(&[(*opacity).into(), order.on_the_wire()]),
            PlaceCheck::Beside { items, state } => Self {
                text: state.clone(),
                ..Self::picking(items)
            },
            PlaceCheck::Under {
                picks,
                users,
                quantifier,
                state,
            } => Self {
                text: state.clone(),
                ..Self::with(picks).about(*users)
            }
            .for_all(*quantifier),
        }
    }
}
