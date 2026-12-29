//! The form of a box that is a button in a menu.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::menu::{About, Against, Asked, Asks, Button, Clause, MenuFault};
use crate::furniture::wired::source::UserSource;
use crate::furniture::wired::variable::{Holder, Variable};

impl Reading<'_> {
    pub(super) fn button(&self, terms: &Terms<'_>) -> Result<Button, Fault> {
        let form = self.form;
        let mut button = Button::on_form(&form.text, &form.numbers);
        if form.text.contains('\t') {
            button.label.clone_from(&form.label);
        }
        for (variable, sent) in button.variables.iter_mut().zip(&form.variables) {
            *variable = Variable::sent(sent);
        }
        for (users, &sent) in button.users.iter_mut().zip(&form.user_sources) {
            *users = UserSource::of(sent).unwrap_or_default();
        }
        let button = button.settled();
        button.check().map_err(Fault::Menu)?;
        if terms.buttons().any(|other| button.is_same_as(other)) {
            return Err(Fault::Menu(MenuFault::TwiceThere));
        }
        let is_for_people = button.is_for_people();
        let are_sound = [About::Seen, About::Working].into_iter().all(|about| {
            let mut clauses = button.clauses(about);
            clauses.all(|clause| can_be_asked(clause, is_for_people, terms))
        });
        if are_sound {
            Ok(button)
        } else {
            Err(Fault::Menu(MenuFault::Clause))
        }
    }
}

/// Whether a clause can be asked in a menu about people, or in one about furniture.
fn can_be_asked(clause: Clause<'_>, is_for_people: bool, terms: &Terms<'_>) -> bool {
    let is_number = |asked: Asked<'_>| {
        let holder = asked.holder()?;
        if is_for_people && holder == Holder::Furni {
            return None;
        }
        terms.is_number_at_any_time(holder, asked.variable?)
    };
    let Some(is_a_number) = is_number(clause.what) else {
        return false;
    };
    match clause.asks {
        Asks::Has | Asks::HasNot => true,
        Asks::Compares(Some(_), Against::Number(_)) => is_a_number,
        Asks::Compares(Some(_), Against::Variable(other)) => {
            is_a_number && is_number(other) == Some(true)
        }
        Asks::Compares(..) | Asks::Nothing => false,
    }
}
