//! The form of a box as somebody would have to fill it in to have one just like it.

use super::{Around, filled, quantifier};
use crate::furniture::wired::form::Form;
use crate::furniture::wired::setup::Setup;
use crate::furniture::{Arrangement, FloorItem, ItemId};

/// The form that sets a box to what this one is set to. What is picked on it has the numbers it has in the room, be it on the
/// floor or on a wall.
pub(crate) fn form(
    shown: &FloorItem,
    setup: &Setup,
    around: &Around<'_>,
    arrangement: &Arrangement,
) -> Form {
    let sheet = filled(shown, setup, false, around, arrangement);
    let numbers = |items: &[ItemId]| items.iter().map(|id| id.get()).collect();
    let mut form = Form {
        picks: numbers(&sheet.picks),
        second_picks: numbers(&sheet.second_picks),
        numbers: sheet.numbers,
        text: sheet.text,
        furni_sources: sheet.furni_sources,
        user_sources: sheet.user_sources,
        variables: sheet.variables,
        ..Form::default()
    };
    match setup {
        Setup::Effect(_) => form.delay = sheet.delay,
        Setup::Condition(_) => form.quantifier = quantifier(sheet.quantifier),
        Setup::Selector(selector) => {
            (form.narrows, form.inverts) = (selector.narrows, selector.inverts);
        }
        _ => {}
    }
    form
}
