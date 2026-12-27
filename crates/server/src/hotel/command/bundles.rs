//! Putting up a room for sale.

use super::{Typed, Typist};
use crate::bundle::{ForSale, PAGE};
use crate::hotel::Hotel;

impl Hotel {
    /// Puts up the room they are in for sale, with all that is in it.
    pub(super) fn put_up_room(&self, by: &Typist, typed: &Typed) {
        let usage = || {
            self.answer(
                by,
                "commands.error.cmd_bundle.missing_params",
                "Proper usage is :bundle <parent_id> <credits> <points> <points_type>",
            );
        };
        if typed.arguments() < 4 {
            return usage();
        }
        if self.shop.has_page_named(&format!("{PAGE}{}", by.room)) {
            return self.answer(
                by,
                "commands.error.cmd_bundle.duplicate",
                "Whoops! Looks like this room is already on sale.",
            );
        }
        let number = |index| typed.argument(index).and_then(|word| word.parse().ok());
        let listing = number(0).zip(number(1)).zip(number(2).zip(number(3))).map(
            |((parent, credits), (points, currency))| ForSale {
                room: by.room,
                parent,
                min_rank: by.rank,
                credits,
                points,
                currency,
            },
        );
        let sound = listing.filter(|listing| listing.has_sound_price(&self.house.money.shown));
        match sound {
            Some(listing) => self.list_room(by.id, listing),
            None => usage(),
        }
    }
}
