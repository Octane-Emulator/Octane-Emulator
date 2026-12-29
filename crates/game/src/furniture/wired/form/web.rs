//! The form of the box that lets programs at the variables of a room.

use super::{Reading, Terms};
use crate::furniture::wired::setup::{Extra, Setup};
use crate::furniture::wired::web::WebKeys;

impl Reading<'_> {
    /// The keys that are left. Only whoever has the box changes anything by its form, for nobody else is shown them.
    pub(super) fn web_keys(&self, before: &Setup, terms: &Terms<'_>) -> WebKeys {
        let before = match before {
            Setup::Extra(Extra::WebApi(keys)) => WebKeys::clone(keys),
            _ => WebKeys::default(),
        };
        let Some(own) = terms.own else {
            return before;
        };
        let before = before.bound_to(own, terms.owner);
        if terms.asker == terms.owner {
            before.after(&self.form.text, self.number(0) == Some(1))
        } else {
            before
        }
    }
}
