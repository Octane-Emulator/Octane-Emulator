//! The variables of a room in the hands of whoever builds with it: the creator tools.
//!
//! Whoever may look into boxes sees which variables there are, who has them and what those are
//! ([`overview`]), and hears of it whenever any of that changes ([`telling`]). They can look at one piece, person or the
//! room by itself ([`inspecting`]) and [change](changing) what that has, and at all that have one variable page by page ([`holders`]), also at what somebody has
//! for good who is [not there](absent).
//!
//! Whoever may set boxes can [give, take and change](writing) all of it by hand, tables among them. Triggers hear of that as of
//! anything else that becomes of a variable, but not as something boxes did. What the boxes do because of it they
//! have done themselves.

mod absent;
mod changing;
mod holders;
mod inspecting;
mod overview;
mod packet;
mod requests;
mod telling;
mod web;
mod writing;

pub use absent::Face;
pub(in crate::room::wired) use absent::Faces;
pub use holders::HolderQuery;
pub use requests::{ByHand, CellQuery, Change, PieceWish, SetNumber, ToolWish, Upkeep};
pub(in crate::room::wired) use telling::Overviews;
pub use web::{WebCall, WebRoom, WebSort, WebVariable};

use super::Keeper;
use crate::furniture::ItemId;
use crate::furniture::wired::{Holder, Origins, Setup};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId, Visitor};
use crate::room::wired::Sway;

/// The parts of the name a client has for a variable that a box makes: what has it, and the box.
fn named(name: &str) -> Option<(Holder, ItemId)> {
    let (sort, number) = name.split_once(':')?;
    let holder = match sort {
        "user" => Holder::User,
        "furni" => Holder::Furni,
        "room" => Holder::Room,
        "ctx" => Holder::Context,
        _ => return None,
    };
    let number = number.parse().ok().filter(|&number: &i32| number > 0)?;
    Some((holder, ItemId::new(number)))
}

impl<C: Client> Room<C> {
    /// Somebody wants something with the variables of the room.
    pub(in crate::room::wired) fn see_to_tools(&mut self, visit: VisitId, wish: ToolWish) {
        match wish {
            ToolWish::ShowAll => self.show_overview(visit),
            ToolWish::Set(wish) => self.set_by_hand(visit, wish.as_deref()),
            ToolWish::Keep(wish) => self.keep_by_hand(visit, wish),
            ToolWish::Clear(name) => self.clear_by_hand(visit, &name),
            ToolWish::Inspect { sort, number } => self.inspect(visit, sort, number),
            ToolWish::Change(change) => self.change_one(visit, &change),
            ToolWish::InspectCells(query) => self.inspect_cells(visit, &query),
            ToolWish::SetCell {
                query,
                cell,
                number,
            } => {
                self.set_cell_by_hand(visit, &query, cell, number);
            }
            ToolWish::Piece(wish) => self.see_to_piece(visit, &wish),
            ToolWish::ShowHolders(name) => self.show_holders(visit, &name),
            ToolWish::PageHolders(query) => self.page_holders(visit, query),
            ToolWish::ShowKept(holder) => self.show_kept(visit, holder),
            ToolWish::SetKept {
                holder,
                variable,
                number,
                action,
            } => self.set_kept(visit, holder, &variable, (number, action)),
            ToolWish::Shift { unit, to, way } => self.shift_by_hand(visit, unit, to, way),
            ToolWish::ShowAgain(id) => self.show_drawings_again(visit, id),
        }
    }

    pub(super) fn may_look_into(&self, visit: VisitId) -> bool {
        let visitor = self.visitor(visit);
        visitor.is_some_and(|visitor| visitor.wired.may_look)
    }

    fn may_set_by_hand(&self, visit: VisitId) -> bool {
        let may_set = |visitor: &Visitor<C>| visitor.wired.may_set != Sway::Nothing;
        self.visitor(visit).is_some_and(may_set)
    }

    /// Whether somebody may take a variable from all that have it, also from who is not there. Only whoever has the box that
    /// makes it may, and staff who have every room; and nobody may of what is the room's.
    fn may_clear(&self, visit: VisitId, id: ItemId) -> bool {
        let is_one = self.wired.setup(id).is_some_and(|setup| {
            matches!(&**setup, Setup::Maker(maker) if matches!(maker.of, Holder::User | Holder::Furni))
        });
        let owner = self.ground.arrangement.item(id).map(|item| item.owner.id);
        self.may_set_by_hand(visit)
            && is_one
            && self
                .visitor(visit)
                .is_some_and(|visitor| visitor.wired.owns_all || owner == Some(visitor.profile.id))
    }

    /// Whether somebody may change what this one has of a variable: anybody who is there, and who is not if they
    /// [may take it](Self::may_clear) from everybody.
    fn may_reach(&self, visit: VisitId, keeper: Keeper, id: ItemId) -> bool {
        self.who_is(keeper).is_some() || self.may_clear(visit, id)
    }

    /// Does something with variables that no box does, and sees to all that comes of it.
    fn change_for<T>(&mut self, origin: u8, what: impl FnOnce(&mut Self) -> T) -> T {
        let before = self.wired.values.change_by(Some(origin));
        let outcome = self.see_to(|room| {
            // It is in the middle of nothing.
            room.wired.nesting = 0;
            what(room)
        });
        self.wired.values.change_by(before);
        outcome
    }

    /// The same for somebody in the creator tools.
    fn change_by_hand<T>(&mut self, what: impl FnOnce(&mut Self) -> T) -> T {
        self.change_for(Origins::TOOLS, what)
    }
}

#[cfg(test)]
mod tests {
    use super::{Holder, ItemId, named};

    #[test]
    fn a_variable_is_known_by_what_has_it_and_its_box() {
        assert_eq!(named("user:12"), Some((Holder::User, ItemId::new(12))));
        assert_eq!(named("room:+5"), Some((Holder::Room, ItemId::new(5))));
        for name in [
            "user:", "user:0", "user:-3", "user:x", "12", "", "~133", "user",
        ] {
            assert_eq!(named(name), None, "{name}");
        }
    }
}
