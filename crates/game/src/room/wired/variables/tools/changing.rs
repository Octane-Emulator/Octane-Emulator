//! What somebody changes about the one thing they look at: a piece, somebody, or the room.
//!
//! It goes for what boxes make and for what is there by itself alike, each by the name the client was [told](super::inspecting)
//! of it. What the thing has can only be set or taken, and what it does not have only be given.

use super::inspecting::unlisted;
use super::requests::Change;
use super::{named, packet};
use crate::furniture::ItemId;
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::moves::Manner;
use crate::room::wired::variables::Keeper;
use crate::room::wired::variables::facts::{MOVES_FREELY, RIGHTS};
use crate::room::wired::variables::reading::Target;

/// What is to be done with a variable, by the client's number.
const SET: i32 = 0;
const GIVE: i32 = 1;
const TAKE: i32 = 2;

impl<C: Client> Room<C> {
    /// Somebody changes something about what they look at. They are told if nothing came of it, and shown all it has then.
    pub(super) fn change_one(&mut self, visit: VisitId, change: &Change) {
        if self.visitor(visit).is_none() {
            return;
        }
        let is_changed =
            self.may_set_by_hand(visit) && self.change_by_hand(|room| room.make_change(change));
        if !is_changed {
            self.tell_one(visit, packet::unchanged());
        }
        self.inspect(visit, change.sort, change.number);
    }

    /// Changes it, and says whether that could be.
    fn make_change(&mut self, change: &Change) -> bool {
        let Change { value, action, .. } = *change;
        let name = change.variable.as_str();
        let Some(keeper) = self.looked_at(change.sort, change.number) else {
            return false;
        };
        let values = self.values_of(keeper);
        let before = values.iter().find(|(own, _)| own == name);
        let before = before.map(|&(_, number)| number);
        if !(SET..=TAKE).contains(&action) || before.is_some() == (action == GIVE) {
            return false;
        }
        if let Some((holder, id)) = named(name) {
            return holder == keeper.holder()
                && self.change_made((keeper, id), before, (value, action));
        }
        let holder = keeper.holder();
        let own = holder.changed_by_hand(name, action != SET);
        let extra = || {
            let mut own = unlisted(holder).iter();
            own.find(|&&own| own == name && action == SET && holder.can_set(own))
        };
        let Some(fact) = own.or_else(|| extra().copied()) else {
            return false;
        };
        let target = Target::Lasting(keeper);
        match (keeper, action) {
            (_, SET) => self.set_fact(target, fact, value, &Manner::by_itself()),
            (Keeper::Piece(id), _) => fact == MOVES_FREELY && self.free(id, action == GIVE),
            (Keeper::Somebody(_), _) if fact == RIGHTS => self.hand_rights(keeper, action == GIVE),
            (Keeper::Somebody(_), _) => {
                let number = if action == GIVE { value } else { 0 };
                self.set_fact(target, fact, number, &Manner::by_itself())
            }
            (Keeper::Room, _) => false,
        }
    }

    /// The same of one that a box makes, `before` being what it was.
    fn change_made(
        &mut self,
        place: (Keeper, ItemId),
        before: Option<i32>,
        (value, action): (i32, i32),
    ) -> bool {
        let (keeper, id) = place;
        if action == SET {
            // It is done even if it was that number already.
            return self.can_be_set(place) && (before == Some(value) || self.set(place, value));
        }
        if self.makes_tables(id, keeper.holder()) {
            // Pets and bots have none.
            if matches!(keeper, Keeper::Somebody(..=0)) {
                return false;
            }
            return if action == GIVE {
                self.give_table_by_hand(place)
            } else {
                self.take_table_by_hand(place)
            };
        }
        if action == GIVE {
            self.give_one(place, value)
        } else {
            self.take_one(place)
        }
    }

    /// Lets a piece on the floor move freely, or no longer, and says whether that is new.
    fn free(&mut self, id: ItemId, is_free: bool) -> bool {
        let is_new = self.wired.values.moves_freely(id) != is_free;
        if !is_new || self.ground.arrangement.floor_item(id).is_none() {
            return false;
        }
        self.wired.values.let_move_freely(id, is_free);
        true
    }

    /// Gives somebody rights or takes them, and says whether they have them otherwise than before.
    fn hand_rights(&mut self, keeper: Keeper, has_rights: bool) -> bool {
        let Some(who) = self.who_is(keeper) else {
            return false;
        };
        let before = self.has_somebody_fact(who, RIGHTS);
        self.set_rights(who, has_rights);
        self.has_somebody_fact(who, RIGHTS) != before
    }
}
