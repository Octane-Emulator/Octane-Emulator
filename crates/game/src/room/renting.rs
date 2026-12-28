//! Furniture that is rented: the time it is still there for, and what happens when that is over.

use super::Room;
use super::ledger::Entry;
use super::visitor::{Client, VisitId};
use crate::furniture::{ItemId, packet};

/// How many cycles go by in a second.
const A_SECOND: u32 = 2;

/// How many cycles go by until it is next looked what is not rented any more: half a minute.
const BETWEEN_LOOKS: u32 = 60;

/// How long it has been since the rents were last gone through.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct RentClock {
    /// In cycles that are no whole second yet.
    since_second: u32,
    /// Whether it was looked at all since the room is open.
    has_looked: bool,
    /// In cycles, since what has run out was taken away.
    since_look: u32,
}

impl<C: Client> Room<C> {
    /// Lets time go by for what is rented. What has run out is gone, though not to the second.
    pub(super) fn run_rents(&mut self, cycles: u32) {
        let clock = &mut self.rents;
        let is_first = !std::mem::replace(&mut clock.has_looked, true);
        let gone_by = clock.since_second.saturating_add(cycles);
        clock.since_second = gone_by.checked_rem(A_SECOND).unwrap_or(0);
        clock.since_look = clock.since_look.saturating_add(cycles);
        let is_time = clock.since_look >= BETWEEN_LOOKS;
        if is_time {
            clock.since_look = 0;
        }
        let seconds = gone_by.div_euclid(A_SECOND);
        self.ground.arrangement.count_down(seconds);
        if is_first || seconds > 0 {
            self.end_leases();
            self.break_promises();
        }
        if !is_time {
            return;
        }
        for (id, owner) in self.ground.arrangement.run_out() {
            if self.do_away_with(id).is_some() {
                self.ledger.enter(Entry::RanOut(id, owner));
            }
        }
    }

    /// Somebody wants to rent something of theirs for longer, or have it for good. The hotel knows what that
    /// costs.
    pub(super) fn ask_rent(&self, visit: VisitId, id: ItemId, is_for_good: bool) {
        let user = self.visitor(visit).map(|visitor| visitor.profile.id);
        let Some(item) = self.ground.arrangement.item(id) else {
            return;
        };
        if user == Some(item.owner.id) && item.rented_for > 0 {
            let article = item.definition.id;
            self.ledger
                .enter(Entry::RentAsked(visit, id, article, is_for_good));
        }
    }

    /// Something is rented for so many seconds from now on, or below zero is its owner's for good.
    pub(super) fn rent(&mut self, id: ItemId, seconds: i32) {
        self.ground.arrangement.rent(id, seconds);
        if let Some(item) = self.ground.arrangement.floor_item(id) {
            self.tell(packet::floor_item_changed(item));
            let squares: Vec<_> = item.footprint().collect();
            self.tell_heights(&squares);
        } else if let Some(item) = self.ground.arrangement.wall_item(id) {
            self.tell(packet::wall_item_changed(item));
        }
    }
}
