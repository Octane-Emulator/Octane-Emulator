//! The forms of boards beside variables.

use super::{Fault, Reading, Terms};
use crate::furniture::wired::leaderboard::{Leaderboard, box_of};
use crate::furniture::wired::variable::Holder;

impl Reading<'_> {
    pub(super) fn leaderboard(&self, terms: &Terms<'_>) -> Result<Leaderboard, Fault> {
        let form = self.form;
        let read = Leaderboard::on_a_form(&form.numbers, &form.board, &form.variables);
        let (board, variables) = read.map_err(Fault::Leaderboard)?;
        // It is looked at all the time, and not only while a stack goes off.
        let is_pointer = |name: &String| {
            let holders = [Holder::User, Holder::Room, Holder::Furni, Holder::Context];
            let mut boxes = holders
                .into_iter()
                .filter_map(|holder| box_of(holder, name));
            boxes.any(|id| terms.is_pointer(id))
        };
        if variables.iter().any(is_pointer) {
            return Err(Fault::NotOutOfStacks);
        }
        Ok(board)
    }
}
