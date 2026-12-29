//! The forms of boxes that have something find its own way to something else.

use super::{Fault, Reading};
use crate::furniture::ItemId;
use crate::furniture::wired::approach::{Approach, ApproachFault, ApproachKind, Errand};
use crate::furniture::wired::source::Picks;

impl Reading<'_> {
    pub(super) fn approach(&self, kind: ApproachKind) -> Result<Approach, Fault> {
        if self.form.delay < 0 {
            return Err(Fault::Approach(ApproachFault::Delay));
        }
        let picks = self.there(0, &self.picks);
        Ok(match kind {
            ApproachKind::Furniture => {
                let number = |index: usize| self.number(index).unwrap_or_default();
                let to_people = match number(0) {
                    0 => false,
                    1 => true,
                    _ => return Err(Fault::Approach(ApproachFault::Distance)),
                };
                let squares = Errand::squares(number(1));
                Approach::Furniture(Errand {
                    picks,
                    to_people,
                    users: self.users(),
                    onto: self.there(1, &self.second_picks),
                    squares: squares.ok_or(Fault::Approach(ApproachFault::Distance))?,
                })
            }
            ApproachKind::People => Approach::People {
                picks,
                users: self.users(),
            },
        })
    }

    /// What was picked for one lot, without what is not there. It is remembered wherever the lot comes from.
    pub(super) fn there(&self, lot: usize, picked: &[ItemId]) -> Picks {
        Picks {
            source: self.furni_source(lot),
            items: self.present(picked),
        }
    }
}
