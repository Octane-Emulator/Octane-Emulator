//! One thing in the room by itself: what it has, what is in its tables, and where and how it is.

use std::sync::Arc;

use super::packet;
use super::requests::{CellQuery, PieceWish, ToolWish};
use crate::floor::{Direction, Position, TileState};
use crate::furniture::ItemId;
use crate::furniture::wired::{Bounty, Described, Extra, Holder, Setup, Sight, Variable};
use crate::room::Room;
use crate::room::visitor::{Client, VisitId};
use crate::room::wired::event::Who;
use crate::room::wired::moves::Manner;
use crate::room::wired::variables::Keeper;
use crate::room::wired::variables::reading::Target;
use crate::room::wired::variables::tables::nothing;

/// What sort of thing is looked at, by the client's number.
const A_PIECE: i32 = ToolWish::A_PIECE;
const SOMEBODY: i32 = 1;
const THE_ROOM: i32 = -10;

/// What is done with something about a piece.
const TO_KNOW: i32 = 0;
const TO_CHANGE: i32 = 1;

/// What can be known and changed of a piece by its name there, with the most it can be.
const OF_PIECES: [(&str, i32); 6] = [
    ("@gravity", 1),
    ("@opacity", 100),
    ("~recolorable_furni.color.rgb", 0xFF_FF_FF),
    ("~recolorable_furni.color.rgb.red", 0xFF),
    ("~recolorable_furni.color.rgb.green", 0xFF),
    ("~recolorable_furni.color.rgb.blue", 0xFF),
];

/// What there is to know of something by itself that is not on the client's list, by its name.
pub(super) const fn unlisted(holder: Holder) -> &'static [&'static str] {
    match holder {
        Holder::Furni => &["@opacity", "@gravity"],
        Holder::User => &["@player_score"],
        Holder::Room => &["@timezone_server"],
        Holder::Context => &[],
    }
}

impl<C: Client> Room<C> {
    /// Whoever goes by a number in the room.
    fn who_goes_by(&self, number: i32) -> Option<Who> {
        let mut everybody = self.everybody();
        let found = everybody.find(|(_, unit)| unit.id() == number);
        found.map(|(who, _)| who)
    }

    /// What is meant by a number of some sort, if it is there.
    pub(super) fn looked_at(&self, sort: i32, number: i32) -> Option<Keeper> {
        let item = ItemId::new(number);
        match sort {
            A_PIECE => {
                let is_there = self.ground.arrangement.item(item).is_some();
                is_there.then_some(Keeper::Piece(item))
            }
            SOMEBODY => self.keeper_of(self.who_goes_by(number)?),
            THE_ROOM => Some(Keeper::Room),
            _ => None,
        }
    }

    /// Shows somebody what a piece, a person or the room has of all the variables there are.
    pub(super) fn inspect(&self, visit: VisitId, sort: i32, number: i32) {
        if !self.may_look_into(visit) {
            return;
        }
        let Some(keeper) = self.looked_at(sort, number) else {
            return;
        };
        let values = self.values_of(keeper);
        let boxes = (sort == A_PIECE).then(|| self.boxes_with(ItemId::new(number)));
        let number = (keeper != Keeper::Room).then(|| match keeper {
            Keeper::Piece(_) => self.shown_number(keeper),
            _ => number,
        });
        let packet = packet::inspection(sort, number, &values, boxes.as_deref());
        self.tell_one(visit, packet);
    }

    /// The variables something has, by the client's names: those that boxes make in the order of the boxes, and then those
    /// that are there by themselves.
    pub(super) fn values_of(&self, keeper: Keeper) -> Vec<(String, i32)> {
        let mut values = self.made_values_of(keeper);
        let target = Target::Lasting(keeper);
        let scene = nothing();
        let number = |name| self.lasting_fact(keeper, name).unwrap_or_default();
        for (id, name, is_a_number) in keeper.holder().built_in() {
            if self.has_fact(target, name, &scene) {
                let number = if is_a_number { number(name) } else { 0 };
                values.push((id.to_owned(), number));
            }
        }
        for &name in unlisted(keeper.holder()) {
            if self.has_fact(target, name, &scene) {
                values.extend(
                    self.lasting_fact(keeper, name)
                        .map(|n| (name.to_owned(), n)),
                );
            }
        }
        values
    }

    /// Those of them that boxes make.
    fn made_values_of(&self, keeper: Keeper) -> Vec<(String, i32)> {
        if !self.is_among_holders(keeper) {
            return Vec::new();
        }
        let holder = keeper.holder();
        let mut known = self.known_variables();
        known.retain(|known| known.holder() == holder);
        known.sort_by_key(Described::id);
        let values = known.iter().filter_map(|known| {
            let held = if keeper == Keeper::Room {
                self.kept_by_room(known)
            } else if known.is_pointer() || known.table().is_some() {
                return None;
            } else {
                self.kept((keeper, known.id()))?
            };
            let name = Variable::Made(known.id()).on_the_wire(holder);
            Some((name, held.number.unwrap_or_default()))
        });
        values.collect()
    }

    /// The boxes that a piece was picked for.
    fn boxes_with(&self, item: ItemId) -> Vec<ItemId> {
        let boxes = self.wired.boxes.iter();
        let boxes = boxes.filter(|(_, placed)| placed.setup.mentions(item));
        boxes.map(|(&id, _)| id).collect()
    }

    /// What somebody means who asks for a table. Whoever goes by a number in the room comes before whose own it is.
    fn owner_of_cells(&self, query: &CellQuery) -> Option<Keeper> {
        match query.sort {
            0 => {
                let id = ItemId::new(query.owner);
                let is_there = self.ground.arrangement.item(id).is_some();
                is_there.then_some(Keeper::Piece(id))
            }
            1 => {
                let is_this = query.owner == 0 || query.owner == self.id.get();
                is_this.then_some(Keeper::Room)
            }
            2 => {
                let mut people = self.visitors.iter();
                let found = people
                    .clone()
                    .find(|visitor| visitor.unit.id() == query.owner);
                let found = found.or_else(|| people.find(|v| v.profile.id == query.owner));
                self.keeper_of(Who::Visitor(found?.visit))
            }
            _ => None,
        }
    }

    /// Shows somebody a page of what is in a table.
    pub(super) fn inspect_cells(&self, visit: VisitId, query: &CellQuery) {
        if self.may_look_into(visit)
            && let Some(text) = self.sight_of(query)
        {
            self.tell_one(visit, packet::cells(&text));
        }
    }

    /// What there is to say of a page of a table, if there is any such table.
    fn sight_of(&self, query: &CellQuery) -> Option<String> {
        let variable = ItemId::new(query.variable);
        let keeper = self.owner_of_cells(query)?;
        let maker = self.wired.maker(variable, keeper.holder())?;
        let layout = maker.table.as_ref()?;
        let reference = self.wired.reference(variable);
        let owner = match keeper {
            Keeper::Somebody(user) => user,
            Keeper::Piece(_) => self.shown_number(keeper),
            Keeper::Room => reference.map_or(self.id.get(), |reference| reference.of.room),
        };
        let sight = Sight {
            holder: keeper.holder(),
            asked: query.owner,
            owner,
            variable,
            name: &maker.name,
            is_borrowed: reference.is_some(),
            is_written: reference.is_none_or(|reference| !reference.is_read_only),
            page: query.page,
            size: query.size,
        };
        let table = self.table_of((keeper, variable));
        Some(sight.text(layout, table.as_deref(), &self.trimmings(variable)))
    }

    /// Somebody types a number in a table. They are shown the page once triggers have done what they do because of it, if it
    /// is another number than before.
    pub(super) fn set_cell_by_hand(
        &mut self,
        visit: VisitId,
        query: &CellQuery,
        (place, column): (i32, i32),
        number: i64,
    ) {
        let variable = ItemId::new(query.variable);
        if !self.may_set_by_hand(visit) {
            return;
        }
        let (Some(keeper), Ok(place)) = (self.owner_of_cells(query), u16::try_from(place)) else {
            return;
        };
        if !self.makes_tables(variable, keeper.holder()) {
            return;
        }
        let is_set =
            self.change_by_hand(|room| room.set_cell((keeper, variable), (place, column), number));
        if is_set {
            self.inspect_cells(visit, query);
        }
    }

    /// Tells somebody something about a piece that is there by itself, once it has been changed if that is wanted.
    pub(super) fn see_to_piece(&mut self, visit: VisitId, wish: &PieceWish) {
        if !self.may_look_into(visit) {
            return;
        }
        let name = match Variable::stored(&format!("internal:{}", wish.name)) {
            Some(Variable::BuiltIn(name)) => name,
            _ => String::new(),
        };
        let one = OF_PIECES.into_iter().find(|(own, _)| *own == name);
        let Some((name, most)) = one else {
            return self.tell_one(visit, packet::piece(wish.item, "", None, false));
        };
        let id = wish.item;
        let is_there = self.has_piece_fact(id, name);
        let is_changed = wish.action == TO_CHANGE && self.may_set_by_hand(visit);
        let is_done = if is_changed {
            if !is_there || !(0..=most).contains(&wish.number) || !Holder::Furni.can_set(name) {
                return self.tell_one(visit, packet::piece(id, name, None, false));
            }
            let target = Target::Lasting(Keeper::Piece(id));
            self.change_by_hand(|room| {
                room.set_fact(target, name, wish.number, &Manner::by_itself())
            })
        } else {
            wish.action == TO_KNOW && is_there
        };
        let number = is_there.then(|| self.lasting_fact(Keeper::Piece(id), name));
        let number = number.map(Option::unwrap_or_default);
        self.tell_one(visit, packet::piece(id, name, number, is_done));
    }

    /// Whether somebody may move somebody in the creator tools: bots, pets and themselves, and others only if it is their
    /// room, or if they hold a right to.
    fn may_shift(&self, visit: VisitId, who: Who) -> bool {
        let Some(visitor) = self.visitor(visit).filter(|_| self.may_set_by_hand(visit)) else {
            return false;
        };
        match who {
            Who::Bot(_) | Who::Pet(_) => true,
            Who::Visitor(other) => {
                other == visit
                    || visitor.profile.id == self.settings.owner.id
                    || visitor.wired.bounty == Bounty::Everything
            }
        }
    }

    /// Somebody has somebody slide to another square, or turn where they are.
    pub(super) fn shift_by_hand(
        &mut self,
        visit: VisitId,
        unit: i32,
        (x, y): (i32, i32),
        way: i32,
    ) {
        let who = self.who_goes_by(unit);
        let Some(who) = who.filter(|&who| self.may_shift(visit, who)) else {
            return;
        };
        let way = Direction::from_rotation(way.rem_euclid(8));
        let Some(unit) = self.unit_of(who) else {
            return;
        };
        let (at, turns) = (unit.position(), unit.body() != way || unit.head() != way);
        let is_there = (x, y) == (i32::from(at.x), i32::from(at.y));
        if !is_there {
            let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
                return;
            };
            let to = Position::new(x, y);
            let state = self.ground.layout.tile(to).map(|tile| tile.state());
            if matches!(state, None | Some(TileState::Invalid | TileState::Blocked)) {
                return;
            }
            let manner = Manner::plain(false, Extra::USUAL_PACE);
            let is_put =
                self.change_by_hand(|room| room.put_somebody_facing(&manner, who, to, Some(way)));
            if is_put {
                self.belong_here(who, to, way);
                return;
            }
        }
        if turns {
            self.turn_at_once(who, way);
            self.belong_here(who, at, way);
        }
    }

    /// A bot that somebody has moved does not go back to where it was.
    fn belong_here(&mut self, who: Who, at: Position, way: Direction) {
        if let Who::Bot(id) = who
            && let Some(resident) = self.residents.iter_mut().find(|r| r.bot.id == id)
        {
            resident.stay_here(at, way);
        }
    }

    /// Somebody has what is drawn of the variables beside a box shown again to everybody. Other rooms know of all that
    /// becomes of it without that.
    pub(super) fn show_drawings_again(&mut self, visit: VisitId, id: ItemId) {
        let setup = self.wired.setup(id).map(Arc::clone);
        let is_shared = matches!(setup.as_deref(), Some(Setup::Extra(Extra::Share(_))));
        if is_shared && self.may_set_by_hand(visit) {
            self.wired.gauges.show_again();
            self.wired.telling.tell_again();
        }
    }
}
