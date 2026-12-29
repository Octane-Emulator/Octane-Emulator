//! Variables that are whole tables, and what has which.
//!
//! What has one and what has a number is kept apart: nothing has both of one variable, for its box says which it is. A
//! table is only ever changed as a whole, so that whoever still has it as it was keeps that: another room that goes by
//! it, or a clerk who writes it down.
//!
//! Effects change tables (`changes`), somebody in the creator tools does (`by_hand`), all boxes read numbers in them (`reading`), a condition can ask for what is in them
//! (`survey`), and an extra marks rows for the rest of its stack (`marks`).

mod by_hand;
mod changes;
pub(super) mod marks;
mod reading;
mod survey;

pub(super) use by_hand::nothing;

use std::sync::Arc;

use super::{Keeper, Place, Values, VariableEntry};
use crate::furniture::ItemId;
use crate::furniture::wired::{Holder, Holdings, Layout, StoredRows, Table, TableLimits};
use crate::room::Room;
use crate::room::ledger::Entry;
use crate::room::visitor::Client;
use crate::room::wired::Wired;

/// How many tables one of them can have, and all in a room together.
const TABLES_EACH: usize = 128;
const TABLES: usize = 4_096;

/// The most numbers there are in a table in any hotel. What is in the database is read whatever this one allows.
pub(super) const MOST_CELLS: usize = 16_384;

/// How many numbers there can be in those, all together.
const CELLS_EACH: usize = MOST_CELLS;
const CELLS: usize = 262_144;

/// A table as it is to be written down.
#[derive(Debug, Clone, PartialEq)]
pub struct TableEntry {
    /// The table.
    pub table: Arc<Table>,
    /// The places in which there may be another row than was written down, or none. If this is nothing it is all of it.
    pub touched: Option<Vec<u16>>,
    /// When it changed, in seconds since 1970.
    pub at: i32,
}

impl Values {
    pub(super) fn table(&self, place: Place) -> Option<&Arc<Table>> {
        self.tables.get(&place)
    }

    /// The same where it can be changed. If there is none this one is put there.
    pub(super) fn table_mut(&mut self, place: Place, otherwise: Arc<Table>) -> &mut Arc<Table> {
        self.tables.entry(place).or_insert(otherwise)
    }

    pub(super) fn put_table(&mut self, place: Place, table: Arc<Table>) {
        self.unread.remove(&place);
        self.tables.insert(place, table);
    }

    pub(super) fn take_table(&mut self, place: Place) -> Option<Arc<Table>> {
        self.unread.remove(&place);
        self.tables.remove(&place)
    }

    /// There are so many rows in the database that nobody can make out.
    pub(super) fn leave_unread(&mut self, place: Place, rows: usize) {
        self.tables.remove(&place);
        self.unread.insert(place, rows);
    }

    pub(super) fn is_unread(&self, place: Place) -> bool {
        self.unread.contains_key(&place)
    }

    /// What has a variable that is a table, and what is in it.
    pub(super) fn tables_of(&self, variable: ItemId) -> Vec<(Keeper, Arc<Table>)> {
        let tables = self.tables.iter();
        let tables = tables.filter(|((_, of), _)| *of == variable);
        tables
            .map(|((keeper, _), table)| (*keeper, Arc::clone(table)))
            .collect()
    }

    /// Whether there is room for a table with so many numbers where there is one with so many now, or none. `counts` says
    /// which variables count, for each room has room for those it makes.
    fn has_room_for(
        &self,
        (keeper, variable): Place,
        cells: usize,
        counts: impl Fn(ItemId) -> bool,
    ) -> bool {
        let before = self.table((keeper, variable)).map(|table| table.cells());
        if before.is_some_and(|before| cells <= before) {
            return true;
        }
        let (mut each, mut all) = ((1, cells), (1, cells));
        for ((other, of), table) in &self.tables {
            if (*other, *of) == (keeper, variable) || !counts(*of) {
                continue;
            }
            all = (all.0 + 1, all.1 + table.cells());
            if *other == keeper {
                each = (each.0 + 1, each.1 + table.cells());
            }
        }
        each.0 <= TABLES_EACH && each.1 <= CELLS_EACH && all.0 <= TABLES && all.1 <= CELLS
    }
}

impl Wired {
    /// How a variable that something of some sort has is laid out, if it is a table that can be got at: one of another room
    /// has to be there still, and as it was when it was chosen.
    pub(super) fn layout(&self, id: ItemId, holder: Holder) -> Option<&Arc<Layout>> {
        let layout = self.maker(id, holder)?.table.as_ref()?;
        let is_there = self
            .reference(id)
            .is_none_or(|reference| self.commons.offers.has_as_it_was(reference));
        is_there.then_some(layout)
    }

    /// The room that has a variable, if it is another.
    fn room_of(&self, id: ItemId) -> Option<i32> {
        self.reference(id).map(|reference| reference.of.room)
    }
}

impl<C: Client> Room<C> {
    /// The room with the tables that were remembered when it closed. The boxes have to be [in it](Self::with_wired).
    ///
    /// Those whose box is gone, or does not make them for good any more, are forgotten, and so are those of furniture
    /// that is gone. One that does not fit what the box says is left as it is, and nothing can be done with it here.
    #[must_use]
    pub fn with_tables(
        mut self,
        kept: impl IntoIterator<Item = (Keeper, ItemId, StoredRows)>,
    ) -> Self {
        for (keeper, variable, rows) in kept {
            let is_there = self.is_here(keeper);
            let is_own = self.wired.reference(variable).is_none();
            let is_kept = self.wired.is_kept(variable, keeper.holder());
            let layout = self.wired.layout(variable, keeper.holder()).map(Arc::clone);
            if let Some(layout) = layout.filter(|_| is_there && is_own && is_kept) {
                let (place, count) = ((keeper, variable), rows.rows.len().max(1));
                if let Some(table) = Table::stored(layout, rows, MOST_CELLS) {
                    self.wired.values.put_table(place, Arc::new(table));
                } else {
                    let variable = variable.get();
                    tracing::warn!(variable, ?keeper, "a table does not fit its box");
                    self.wired.values.leave_unread(place, count);
                }
            } else if !is_there || !self.is_unset(variable) {
                let entry = VariableEntry::Untabled(keeper, variable);
                self.ledger.enter(Entry::Variable(entry));
            }
        }
        self
    }

    /// Whether the variable a box makes is a table.
    pub(super) fn is_table(&self, id: ItemId) -> bool {
        let made = self.wired.setup(id).and_then(|setup| setup.made());
        made.is_some_and(|made| made.table.is_some())
    }

    /// Whether something that has variables is still in the room, as far as that matters: whoever has left may come back.
    pub(super) fn is_here(&self, keeper: Keeper) -> bool {
        match keeper {
            Keeper::Piece(id) => self.ground.arrangement.item(id).is_some(),
            Keeper::Somebody(_) | Keeper::Room => true,
        }
    }

    const fn table_limits(&self) -> TableLimits {
        self.settings.wired.limits.tables
    }

    /// Has it written down what is in a table now, if it is for good. If only some of it was `touched` the rest is
    /// written down already.
    fn note_table(&mut self, place: Place, touched: Option<Vec<u16>>) {
        let (keeper, variable) = place;
        if !self.wired.is_kept(variable, keeper.holder()) {
            return;
        }
        if let Some(table) = self.wired.values.table(place) {
            let entry = TableEntry {
                table: Arc::clone(table),
                touched,
                at: self.wired.seconds(),
            };
            self.note(VariableEntry::Tabled(keeper, variable, entry));
        }
    }

    /// What there is of the variable a box makes.
    pub(in crate::room::wired) fn holdings_of(&self, id: ItemId) -> Holdings {
        let values = &self.wired.values;
        let tables = values.tables.iter();
        let tables = tables.map(|(place, table)| (place, table.len()));
        let unread = values.unread.iter().map(|(place, &rows)| (place, rows));
        let rows = tables.chain(unread).filter(|((_, of), _)| *of == id);
        Holdings {
            has_numbers: values.of(id).next().is_some(),
            rows: rows.map(|(_, rows)| rows).max().unwrap_or_default(),
        }
    }

    /// A box that makes a table has been set. All there are of it are laid out as it says now, which can only be another
    /// way if that fits or there is nothing in them.
    pub(super) fn settle_tables(&mut self, id: ItemId) {
        let made = self.wired.setup(id).and_then(|setup| setup.made());
        let layout = made.and_then(|made| made.table.as_ref()).map(Arc::clone);
        for (keeper, table) in self.wired.values.tables_of(id) {
            let place = (keeper, id);
            let Some(layout) = &layout else {
                self.wired.values.take_table(place);
                if self.wired.is_kept(id, keeper.holder()) {
                    self.note(VariableEntry::Untabled(keeper, id));
                }
                continue;
            };
            if let Some(table) = laid_out_as(&table, layout) {
                self.wired.values.put_table(place, Arc::new(table));
            }
        }
    }

    /// Another room may have changed a table of this one before it heard that this lays it out anew. What comes of that is
    /// told to everybody.
    pub(super) fn lay_out_as_said(&mut self, place: Place) {
        let (keeper, variable) = place;
        let layout = self.wired.layout(variable, keeper.holder()).map(Arc::clone);
        let table = self.wired.values.table(place).map(Arc::clone);
        if let Some((layout, table)) = layout.zip(table)
            && let Some(table) = laid_out_as(&table, &layout)
        {
            self.wired.values.put_table(place, Arc::new(table));
            self.note_table(place, None);
        }
    }

    /// Writes down all tables a box makes, which were not for good before.
    pub(super) fn note_tables(&mut self, id: ItemId) {
        for (keeper, _) in self.wired.values.tables_of(id) {
            self.note_table((keeper, id), None);
        }
    }

    /// Whether what somebody or something has of one variable can be changed to a table with so many numbers.
    fn has_room_for(&self, place: Place, cells: usize) -> bool {
        let room = self.wired.room_of(place.1);
        let counts = |other: ItemId| self.wired.room_of(other) == room;
        self.wired.values.has_room_for(place, cells, counts)
    }
}

/// What a table is once it is laid out like this, if that is another way: what is in it as far as it fits, or nothing.
fn laid_out_as(table: &Table, layout: &Arc<Layout>) -> Option<Table> {
    if table.layout() == layout {
        None
    } else if table.layout().fits_in(layout) {
        Some(table.recast(layout))
    } else {
        Some(Table::new(Arc::clone(layout)))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{CELLS, CELLS_EACH, TABLES, TABLES_EACH, Values};
    use crate::furniture::ItemId;
    use crate::furniture::wired::{Description, Layout, StoredRows, Table};
    use crate::room::wired::variables::Keeper;

    /// A table with eight columns and so many rows.
    fn table(rows: u16) -> Option<Arc<Table>> {
        let field = |number: i32| format!(r#"{{"id":{number},"name":"c{number}"}}"#);
        let fields: Vec<String> = (1..=8).map(field).collect();
        let text = format!(
            r#"{{"valueShape":"array","arrayFormat":"record","maxEntries":2048,"nextFieldId":0,"fields":[{}]}}"#,
            fields.join(",")
        );
        let description: Description = serde_json::from_str(&text).ok()?;
        let layout = Layout::described(&description, Layout::MOST_ROWS).ok()??;
        let rows = StoredRows {
            length: rows.into(),
            rows: Vec::new(),
        };
        Table::stored(Arc::new(layout), rows, usize::MAX).map(Arc::new)
    }

    /// Whether there is room for one with so many numbers, where each of so many has so many with so many rows.
    fn has_room(keepers: i32, each: i32, rows: u16, cells: usize) -> bool {
        let mut values = Values::default();
        let table = table(rows);
        for (keeper, variable) in (1..=keepers).flat_map(|k| (1..=each).map(move |v| (k, v))) {
            if let Some(table) = &table {
                let place = (Keeper::Somebody(keeper), ItemId::new(variable));
                values.put_table(place, Arc::clone(table));
            }
        }
        let new = (Keeper::Somebody(1), ItemId::new(9_999));
        let counts = |variable: ItemId| variable != ItemId::new(8_888);
        // One of another room does not count here.
        if let Some(table) = table {
            values.put_table((Keeper::Somebody(1), ItemId::new(8_888)), table);
        }
        values.has_room_for(new, cells, counts)
    }

    #[test]
    fn there_is_only_room_for_so_many() {
        let each = i32::try_from(TABLES_EACH).unwrap_or_default();
        assert!(has_room(1, each - 1, 0, 0));
        assert!(!has_room(1, each, 0, 0));
        let keepers = i32::try_from(TABLES.div_euclid(TABLES_EACH)).unwrap_or_default();
        assert!(!has_room(keepers + 1, each - 1, 0, 0));
        assert!(has_room(1, 7, 256, CELLS_EACH - 7 * 2_048));
        assert!(!has_room(1, 7, 256, CELLS_EACH - 7 * 2_048 + 1));
        assert!(has_room(127, 1, 256, 2_048));
        assert!(!has_room(128, 1, 256, 2_048));
        assert_eq!(CELLS, 128 * 2_048);
    }

    #[test]
    fn a_table_can_always_get_smaller() {
        let mut values = Values::default();
        let place = (Keeper::Room, ItemId::new(1));
        for number in 0..200 {
            if let Some(table) = table(256) {
                values.put_table((Keeper::Room, ItemId::new(number)), table);
            }
        }
        assert!(values.has_room_for(place, 2_048, |_| true));
        assert!(!values.has_room_for(place, 2_049, |_| true));
    }
}
