//! Tables in the hands of somebody in the creator tools. None of it is work for wired, so there is no end to how much
//! somebody does, but how much there can be in tables holds for them as well.

use std::sync::Arc;

use super::super::reading::Target;
use super::super::{Place, VariableEntry};
use super::reading::Bearer;
use crate::furniture::ItemId;
use crate::furniture::wired::{Handling, Moments, Operation, Table, TableNews};
use crate::room::Room;
use crate::room::visitor::Client;
use crate::room::wired::event::{Cause, Event};
use crate::room::wired::stack::Scene;

/// A scene in which nothing has happened.
pub(in crate::room::wired::variables) fn nothing() -> Scene {
    Scene::new(ItemId::new(0), Event::new(Cause::Varied, None), 0)
}

impl<C: Client> Room<C> {
    /// The table something has of a variable, if it is there.
    pub(in crate::room::wired::variables) fn table_of(
        &self,
        (keeper, variable): Place,
    ) -> Option<Arc<Table>> {
        self.table_at(Target::Lasting(keeper), variable, &nothing())
    }

    /// Gives something a table with nothing in it, or empties the one it has. Says whether anything came of it.
    pub(in crate::room::wired::variables) fn give_table_by_hand(&mut self, place: Place) -> bool {
        let (keeper, variable) = place;
        let target = Target::Lasting(keeper);
        let layout = self.wired.layout(variable, keeper.holder()).map(Arc::clone);
        let Some(layout) = layout.filter(|_| self.may_change(target, variable)) else {
            return false;
        };
        let length = self.table_of(place).map(|table| table.len());
        if length == Some(0) || !self.has_room_for(place, 0) {
            return false;
        }
        let table = Arc::new(Table::new(layout));
        self.wired.values.put_table(place, table);
        self.note_table(place, None);
        let news = length.map_or_else(TableNews::created, |length| {
            TableNews::handled(Handling::Clear, (0, 0), (length, 0))
        });
        let event = self.table_event(variable, Bearer::plain(target), news);
        self.interject(&event);
        true
    }

    /// Takes a table from something, and says whether it had one. Triggers hear of that, which they do not if an effect does
    /// so.
    pub(in crate::room::wired::variables) fn take_table_by_hand(&mut self, place: Place) -> bool {
        let (keeper, variable) = place;
        if !self.may_write(place) || self.wired.values.take_table(place).is_none() {
            return false;
        }
        if self.wired.is_kept(variable, keeper.holder()) {
            self.note(VariableEntry::Untabled(keeper, variable));
        }
        self.tell_of(place, Moments::LOST, (None, None));
        true
    }

    /// Sets a number in the table something has, and says whether anything is another than it was.
    pub(in crate::room::wired::variables) fn set_cell(
        &mut self,
        place: Place,
        cell: (u16, i32),
        number: i64,
    ) -> bool {
        let (keeper, variable) = place;
        let target = Target::Lasting(keeper);
        let before = self.table_of(place).map_or(0, |table| table.len());
        let step = (Operation::Set, number);
        let of = (target, variable);
        let Some((exchange, after)) = self.change_number(of, cell, step, &nothing()) else {
            return false;
        };
        let news = TableNews::number(cell.1, exchange, (before, after));
        let event = self.table_event(variable, Bearer::plain(target), news);
        self.interject(&event);
        true
    }
}
