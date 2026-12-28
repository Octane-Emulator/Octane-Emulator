//! Asking for what is in tables.

use super::reading::{Bearer, is_met};
use crate::furniture::wired::{State, Survey, Table};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::stack::Scene;

fn counted(count: usize) -> i64 {
    i64::try_from(count).unwrap_or(i64::MAX)
}

impl<C: Client> Room<C> {
    /// Whether what is in the tables a condition is about is as it is to be.
    pub(in crate::room::wired) fn surveys(&self, survey: &Survey, scene: &Scene) -> bool {
        let what = survey.table.subject(&survey.items);
        if self.layout_of(&what).is_none() {
            return false;
        }
        survey
            .quantifier
            .holds(self.bearers(&what, scene), |bearer| {
                let variable = what.made();
                let table =
                    variable.and_then(|variable| self.table_at(bearer.target, variable, scene));
                table.is_some_and(|table| {
                    if survey.is_about_state {
                        self.is_in_state(survey, &table, bearer, scene)
                    } else {
                        self.has_rows_like(survey, &table, bearer, scene)
                    }
                })
            })
    }

    fn is_in_state(&self, survey: &Survey, table: &Table, bearer: Bearer, scene: &Scene) -> bool {
        let number = match survey.state {
            State::Empty => return table.is_empty(),
            State::Full => return table.room_left() == 0,
            State::Length => table.len(),
            State::Room => table.room_left(),
        };
        let other = self.amount(&survey.with, &survey.items, bearer, scene);
        other.is_some_and(|other| survey.order.holds(counted(number), other))
    }

    fn has_rows_like(&self, survey: &Survey, table: &Table, bearer: Bearer, scene: &Scene) -> bool {
        let items = &survey.items;
        let Some(criteria) = self.settled(&survey.criteria, items, bearer, scene) else {
            return false;
        };
        let is_met = |row| is_met(table, row, &criteria, survey.is_any_enough);
        if survey.is_about_one {
            let place = self.row_at(&survey.place, items, table.layout(), bearer, scene);
            return place.and_then(|place| table.row(place)).is_some_and(is_met);
        }
        let number = if survey.share.takes_number() {
            self.amount(&survey.count, items, bearer, scene)
        } else {
            Some(0)
        };
        let met = table.rows().filter(|(_, row)| is_met(row)).count();
        number.filter(|&number| number >= 0).is_some_and(|number| {
            survey
                .share
                .is_met(counted(met), counted(table.len()), number)
        })
    }
}
