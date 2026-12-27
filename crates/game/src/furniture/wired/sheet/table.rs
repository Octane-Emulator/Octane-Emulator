//! What is typed on the forms of boxes that have to do with tables.

use super::Around;
use crate::furniture::ItemId;
use crate::furniture::wired::setup::{Check, Deed, Extra, Setup, Trigger};
use crate::furniture::wired::table::{
    Cells, ChangeCells, CompareCells, Description, OneCell, RowCell, written,
};
use crate::furniture::wired::variable::{Holder, Subject, Variable};
use crate::furniture::wired::wording::{Insert, Written};

impl Around<'_> {
    /// Whether a variable that something of some sort has is a table.
    fn is_table(&self, of: Holder, variable: Option<&Variable>) -> bool {
        let Some(Variable::Made(id)) = variable else {
            return false;
        };
        let id: ItemId = *id;
        let mut known = self.known.iter();
        known.any(|known| known.is(id, of) && known.table().is_some())
    }

    fn has_table(&self, what: &Subject) -> bool {
        self.is_table(what.holder, what.variable.as_ref())
    }
}

/// What is typed on the form of a box, if that depends on which variables are tables.
pub(super) fn text(setup: &Setup, around: &Around<'_>) -> Option<String> {
    match setup {
        Setup::Maker(maker) => {
            let table = maker.table.as_deref()?;
            let description = Description::of(&maker.name, table);
            Some(written(&description.with_limits(around.tables)))
        }
        Setup::Trigger(Trigger::Varied(watch)) => {
            let is_one = around.is_table(watch.holder, watch.variable.as_ref());
            is_one.then(|| written(&watch.table.unwrap_or_default()))
        }
        Setup::Effect(effect) => match &effect.deed {
            Deed::Tabulate(upkeep) => {
                let delay = effect.delay.number();
                Some(upkeep.on_a_form(delay, &around.known, around.tables))
            }
            Deed::Change { what, by, .. } => {
                what.cell.as_ref()?;
                Some(written(&ChangeCells::from(Cells::of(what, by))))
            }
            _ => None,
        },
        Setup::Condition(condition) => match &condition.check {
            Check::Survey(survey) => Some(survey.on_a_form(&around.known, around.tables)),
            Check::Has { what, by_row, .. } => around.has_table(what).then(|| {
                let address = what.cell.clone().unwrap_or_default();
                written(&RowCell::new(*by_row, address))
            }),
            Check::Compares { what, with, .. } => {
                let is_one =
                    around.has_table(what) || (with.is_variable && around.has_table(&with.what));
                is_one.then(|| written(&CompareCells::from(Cells::of(what, with))))
            }
            _ => None,
        },
        Setup::Extra(Extra::Bookmark(mark)) => Some(mark.on_a_form(&around.known, around.tables)),
        Setup::Extra(Extra::Insert(Insert {
            name,
            what: Written::Number { what, .. },
            between,
            ..
        })) => around.has_table(what).then(|| {
            let address = what.cell.clone().unwrap_or_default();
            format!("{name}\t{between}\t{}", written(&OneCell { address }))
        }),
        _ => None,
    }
}
