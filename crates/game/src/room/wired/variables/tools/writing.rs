//! Variables being given, taken and changed by somebody in the creator tools.
//!
//! What they do reaches whoever is there. What somebody has who is not there only whoever has the box of the variable can
//! touch, and the overview does not do so: that is what [`absent`](super::absent) is for.

use super::requests::{ByHand, SetNumber, Upkeep};
use super::{named, packet};
use crate::furniture::ItemId;
use crate::furniture::wired::{Held, Holder, Moments, PartId, Variable};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::moves::Manner;
use crate::room::wired::variables::reading::Target;
use crate::room::wired::variables::{Keeper, Place, VariableEntry};

/// What stands before the name of a variable that is there by itself.
const BUILT_IN: &str = "internal:";

/// What of people can be set by its name there.
const HEIGHT: &str = "@altitude";

/// What something is that has variables, by the number that is stored for its sort. Any there is not is for people.
pub(super) const fn keeper(sort: i32, number: i32) -> Keeper {
    match sort {
        1 => Keeper::Piece(ItemId::new(number)),
        3 => Keeper::Room,
        _ => Keeper::Somebody(number),
    }
}

impl<C: Client> Room<C> {
    /// Somebody types a number for a variable. They are shown how all of them are then.
    pub(super) fn set_by_hand(&mut self, visit: VisitId, wish: Option<&SetNumber>) {
        if let Some(wish) = wish.filter(|_| self.may_set_by_hand(visit)) {
            if wish.name.is_empty() {
                self.set_made(visit, wish);
            } else if wish.variable == 0 {
                self.set_built_in(wish);
            }
        }
        self.show_overview(visit);
    }

    /// Sets the number of one that a box makes.
    fn set_made(&mut self, visit: VisitId, wish: &SetNumber) {
        let place = (keeper(wish.sort, wish.target), ItemId::new(wish.variable));
        let is_somebody = matches!(place.0, Keeper::Somebody(_));
        if is_somebody && !self.may_reach(visit, place.0, place.1) {
            return self.tell_one(visit, packet::not_theirs());
        }
        if self.is_there(place.0) && self.can_be_set(place) {
            self.change_by_hand(|room| room.set(place, wish.number));
        }
    }

    /// Sets the score of a team, or how high somebody is.
    fn set_built_in(&mut self, wish: &SetNumber) {
        let keeper = keeper(wish.sort, wish.target);
        let name = wish.name.strip_prefix(BUILT_IN);
        let Some(Variable::BuiltIn(name)) = name.and_then(|_| Variable::stored(&wish.name)) else {
            return;
        };
        let is_one = match keeper {
            Keeper::Room => wish.target == 0 || wish.target == self.id.get(),
            Keeper::Somebody(user) => user > 0 && name == HEIGHT,
            Keeper::Piece(_) => false,
        };
        if is_one {
            let target = Target::Lasting(keeper);
            self.change_by_hand(|room| {
                room.set_fact(target, &name, wish.number, &Manner::by_itself())
            });
        }
    }

    /// Whether whatever has variables is in the room now.
    pub(super) fn is_there(&self, keeper: Keeper) -> bool {
        match keeper {
            Keeper::Somebody(_) => self.who_is(keeper).is_some(),
            keeper => self.is_here(keeper),
        }
    }

    /// Whether something can have a variable, and somebody can do something with it.
    fn can_be_written(&self, (keeper, id): Place) -> bool {
        let known = self.known(id, keeper.holder());
        known.is_some_and(|known| !known.is_fixed) && self.wired.pointer(id).is_none()
    }

    /// The same of its number.
    pub(super) fn can_be_set(&self, place: Place) -> bool {
        let known = self.known(place.1, place.0.holder());
        self.can_be_written(place) && known.is_some_and(|known| known.has_number)
    }

    /// Whether what a box makes for some sort of thing is a table.
    pub(super) fn makes_tables(&self, id: ItemId, holder: Holder) -> bool {
        let maker = self.wired.maker(id, holder);
        maker.is_some_and(|maker| maker.table.is_some())
    }

    /// Somebody gives a variable or takes it. They are shown how all of them are then.
    pub(super) fn keep_by_hand(&mut self, visit: VisitId, wish: Option<ByHand>) {
        if let Some(wish) = wish.filter(|_| self.may_set_by_hand(visit)) {
            self.give_or_take(visit, wish);
        }
        self.show_overview(visit);
    }

    fn give_or_take(&mut self, visit: VisitId, wish: ByHand) {
        let place = (keeper(wish.sort, wish.target), ItemId::new(wish.variable));
        let (keeper, id) = place;
        if wish.what == Upkeep::Clear {
            if self.may_clear(visit, id) {
                self.change_by_hand(|room| room.take_from_all(id, keeper.holder()));
            } else {
                self.tell_one(visit, packet::not_theirs());
            }
            return;
        }
        let is_there = self.is_there(keeper);
        if self.makes_tables(id, keeper.holder()) {
            // Pets and bots have none.
            if !is_there || matches!(keeper, Keeper::Somebody(..=0)) {
                return;
            }
            self.change_by_hand(|room| match wish.what {
                Upkeep::Take => room.take_table_by_hand(place),
                _ => room.give_table_by_hand(place),
            });
            return;
        }
        if wish.what == Upkeep::Take {
            let is_somebody = matches!(keeper, Keeper::Somebody(_));
            if is_somebody && !self.may_reach(visit, keeper, id) {
                return self.tell_one(visit, packet::not_theirs());
            }
            if is_there {
                self.change_by_hand(|room| room.take_one(place));
            }
        } else if is_there {
            self.change_by_hand(|room| room.give_one(place, wish.number));
        }
    }

    /// Gives something a variable, with this number if it has any. Whoever has it already has it anew.
    pub(super) fn give_one(&mut self, place: Place, number: i32) -> bool {
        if !self.can_be_written(place) {
            return false;
        }
        if place.0 == Keeper::Room {
            return self.can_be_set(place) && self.set(place, number);
        }
        let has_number = self.can_be_set(place);
        self.assign(place, has_number.then_some(number), true)
    }

    /// Takes a variable from something, if that is a variable of its own.
    pub(super) fn take_one(&mut self, place: Place) -> bool {
        let (keeper, id) = place;
        let is_a_part = PartId::of(id, keeper.holder()).is_some();
        !is_a_part && self.can_be_written(place) && self.withdraw(place)
    }

    /// Somebody takes a variable from all that have it, by the client's name for it.
    pub(super) fn clear_by_hand(&mut self, visit: VisitId, name: &str) {
        if !self.may_set_by_hand(visit) {
            return;
        }
        let Some((holder @ (Holder::User | Holder::Furni), id)) = named(name) else {
            return;
        };
        if self.may_clear(visit, id) {
            self.change_by_hand(|room| room.take_from_all(id, holder));
        } else {
            self.tell_one(visit, packet::not_theirs());
        }
    }

    /// Takes a variable a box makes from all that have it, be they there or not, and says how many those were. Triggers only
    /// hear of those that are there.
    pub(super) fn take_from_all(&mut self, id: ItemId, holder: Holder) -> usize {
        let is_borrowed = self.wired.reference(id).is_some();
        if is_borrowed || self.wired.own_maker(id, holder).is_none() {
            return 0;
        }
        let held = self.wired.values.of(id);
        let held = held.map(|one| self.as_of_today(id, one));
        let held: Vec<(Keeper, Held)> = held.collect();
        let tables = self.wired.values.tables_of(id).into_iter();
        let nothing = |(keeper, _)| (keeper, Held::default());
        let is_table = self.makes_tables(id, holder);
        let held: Vec<(Keeper, Held)> = held.into_iter().chain(tables.map(nothing)).collect();
        if self.wired.is_kept(id, holder) {
            self.note(VariableEntry::Gone(id, holder));
        }
        self.wired.values.retain(|_, variable| variable != id);
        for &(keeper, held) in &held {
            if !self.is_there(keeper) {
                continue;
            }
            let numbers = (Some(held.number.unwrap_or_default()), None);
            self.tell_of((keeper, id), Moments::LOST, numbers);
            if !is_table {
                self.tell_of_levels((keeper, id), Moments::LOST, numbers);
            }
        }
        held.len()
    }
}
