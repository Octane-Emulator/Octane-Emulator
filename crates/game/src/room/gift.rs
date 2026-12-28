//! Opening a gift.

use super::Room;
use super::clock::{Countdown, seconds};
use super::ledger::Entry;
use super::spending::End;
use super::visitor::{Client, VisitId};
use crate::furniture::{Gift, ItemId, Shown, Stage, packet};

/// What is in the name of a box that bursts, and does not simply open.
const BURSTS: &str = "present_wrap";
/// How long a box bursts before what is in it comes out, and how long it is seen after that.
const BURSTS_FOR: u32 = seconds(1);
const SEEN_FOR: u32 = seconds(5);

/// A gift that somebody is opening.
#[derive(Debug)]
pub(super) struct Opening {
    item: ItemId,
    /// Whether what is in it is still to come out. After that the box is still to go.
    is_full: bool,
    left: Countdown,
}

impl<C: Client> Room<C> {
    /// Whether somebody is opening this. It stays where it is until that is done.
    pub(super) fn is_opening(&self, id: ItemId) -> bool {
        self.gifts.iter().any(|gift| gift.item == id)
    }

    /// Somebody opens a gift of theirs, or a box of the recycler, where they have rights.
    pub(super) fn unwrap_gift(&mut self, visit: VisitId, id: ItemId) {
        let item = self.ground.arrangement.item(id);
        let is_from_recycler = item.is_some_and(|item| {
            item.definition.is_recycler_box() && item.definition.kind.shown != Shown::Gift
        });
        if is_from_recycler {
            if self.check_rights(visit).is_ok() {
                self.use_up(visit, id, End::Prize);
            }
            return;
        }
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let gift = self.ground.arrangement.floor_item(id).filter(|gift| {
            gift.item.definition.kind.shown == Shown::Gift
                && Some(gift.item.owner.id) == user
                // Nobody knows what is in it, so it stays as it is.
                && Gift::read(&gift.item.state).contents.is_some()
        });
        let Some(bursts) = gift.map(|gift| gift.item.definition.name.contains(BURSTS)) else {
            return;
        };
        if self.check_rights(visit).is_err() || self.is_opening(id) {
            return;
        }
        if !bursts {
            self.empty(id);
            self.take_box_away(id);
            return;
        }
        self.gifts.push(Opening {
            item: id,
            is_full: true,
            left: Countdown::of(BURSTS_FOR),
        });
        self.ground.arrangement.set_stage(id, Stage::Bursting);
        if let Some(gift) = self.ground.arrangement.floor_item(id).cloned() {
            self.tell(packet::floor_item_changed(&gift));
            self.tell_heights(&gift.footprint().collect::<Vec<_>>());
        }
    }

    /// Lets time go by for the gifts that are being opened.
    pub(super) fn burst_gifts(&mut self, cycles: u32) {
        let mut due = Vec::new();
        self.gifts.retain_mut(|gift| {
            if !gift.left.pass(cycles) {
                return true;
            }
            due.push((gift.item, gift.is_full));
            gift.left = Countdown::of(SEEN_FOR);
            std::mem::replace(&mut gift.is_full, false)
        });
        for (id, is_full) in due {
            if is_full {
                self.empty(id);
            } else {
                self.take_box_away(id);
            }
        }
    }

    /// What is in a gift is its owner's from now on.
    fn empty(&self, id: ItemId) {
        if let Some(gift) = self.ground.arrangement.floor_item(id) {
            self.ledger
                .enter(Entry::Unwrapped(Box::new(gift.item.clone())));
        }
    }

    /// The box of a gift is of no more use.
    fn take_box_away(&mut self, id: ItemId) {
        self.drop_variables(id);
        self.wired.forget(id);
        if let Some(gone) = self.ground.arrangement.take(id) {
            self.see_gone(&gone, packet::box_removed(&gone));
        }
    }
}
