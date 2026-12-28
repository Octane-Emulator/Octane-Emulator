//! The tables themselves: what somebody or something has of a variable that is one.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use super::{Handling, Layout, Rows};
use crate::furniture::wired::variable::Operation;

/// Which row it is, wherever it lies. Nothing is written down of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowId(u64);

impl RowId {
    /// That of a new row. No other has the same as long as the hotel runs, for tables go from room to room.
    fn next() -> Self {
        static LAST: AtomicU64 = AtomicU64::new(0);
        Self(LAST.fetch_add(1, Ordering::Relaxed))
    }
}

/// A row of a table.
#[derive(Debug, Clone)]
pub struct TableRow {
    id: RowId,
    /// Its numbers, in the order of the columns.
    numbers: Vec<i64>,
}

impl TableRow {
    fn new(numbers: Vec<i64>) -> Self {
        Self {
            id: RowId::next(),
            numbers,
        }
    }

    /// Which it is.
    #[must_use]
    pub const fn id(&self) -> RowId {
        self.id
    }
}

/// Two rows are the same if they have the same numbers.
impl PartialEq for TableRow {
    fn eq(&self, other: &Self) -> bool {
        self.numbers == other.numbers
    }
}

/// What the database has of a table: how long it is, if its rows follow one another, and the numbers of each row by
/// their columns.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoredRows {
    /// How many rows there are, or zero if each has a place of its own.
    pub length: i32,
    /// The rows by their places, with the numbers in each by the numbers of their columns.
    pub rows: Vec<(i32, Vec<(i32, i64)>)>,
}

/// What has become of a number in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Exchange {
    /// The row it is in.
    pub(crate) row: u16,
    pub(crate) before: i64,
    pub(crate) after: i64,
}

/// A table with what is in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    layout: Arc<Layout>,
    /// The rows by their places. If they follow one another there is none missing between two.
    rows: BTreeMap<u16, TableRow>,
}

impl Table {
    /// One with nothing in it.
    #[must_use]
    pub const fn new(layout: Arc<Layout>) -> Self {
        Self {
            layout,
            rows: BTreeMap::new(),
        }
    }

    /// One as the database has it, if that is one that is laid out like this and has no more numbers than this.
    #[must_use]
    pub fn stored(layout: Arc<Layout>, stored: StoredRows, cells: usize) -> Option<Self> {
        let length = u16::try_from(stored.length).ok()?;
        let is_listed = layout.rows == Rows::Listed;
        if length > layout.most || (!is_listed && length > 0) {
            return None;
        }
        let nothing = || TableRow::new(vec![0; layout.columns.len()]);
        let mut rows: BTreeMap<u16, TableRow> =
            (0..length).map(|place| (place, nothing())).collect();
        let end = if is_listed { length } else { layout.most };
        for (place, numbers) in stored.rows {
            let place = u16::try_from(place).ok().filter(|&place| place < end)?;
            let mut row = nothing();
            for (column, number) in numbers {
                *row.numbers.get_mut(layout.position(column)?)? = number;
            }
            rows.insert(place, row);
        }
        let table = Self { layout, rows };
        (table.cells() <= cells).then_some(table)
    }

    /// How it is laid out.
    #[must_use]
    pub const fn layout(&self) -> &Arc<Layout> {
        &self.layout
    }

    /// How many rows there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// How many more there is room for.
    #[must_use]
    pub fn room_left(&self) -> usize {
        usize::from(self.layout.most).saturating_sub(self.len())
    }

    /// How many numbers there are.
    #[must_use]
    pub fn cells(&self) -> usize {
        self.len() * self.layout.columns.len()
    }

    /// The rows, by their places.
    pub fn rows(&self) -> impl Iterator<Item = (u16, &TableRow)> {
        self.rows.iter().map(|(&place, row)| (place, row))
    }

    /// The row in some place.
    #[must_use]
    pub fn row(&self, place: u16) -> Option<&TableRow> {
        self.rows.get(&place)
    }

    /// The places in which there is another row than in one that is laid out like this, or none any more.
    pub(crate) fn places_unlike(&self, before: &Self) -> Vec<u16> {
        let numbers = |table: &Self, place| table.row(place).map(|row| row.numbers.clone());
        let places = self.rows.keys().chain(before.rows.keys());
        let mut places: Vec<u16> = places.copied().collect();
        places.sort_unstable();
        places.dedup();
        places.retain(|&place| numbers(self, place) != numbers(before, place));
        places
    }

    /// The place some row is in now, if it is still there.
    #[must_use]
    pub fn place_of(&self, id: RowId) -> Option<u16> {
        let mut rows = self.rows();
        rows.find(|(_, row)| row.id == id).map(|(place, _)| place)
    }

    /// The number of a row that is in some column.
    #[must_use]
    pub fn number(&self, row: &TableRow, column: i32) -> Option<i64> {
        let position = self.layout.position(column)?;
        row.numbers.get(position).copied()
    }

    /// The numbers of a row, each with the number of its column.
    pub fn numbers<'a>(&'a self, row: &'a TableRow) -> impl Iterator<Item = (i32, i64)> + 'a {
        let columns = self.layout.columns.iter();
        columns
            .zip(&row.numbers)
            .map(|(column, &number)| (column.number, number))
    }

    /// Whether there is room for one more row, and for so many numbers.
    fn has_room(&self, cells: usize) -> bool {
        let columns = self.layout.columns.len();
        self.room_left() > 0 && self.cells() + columns <= cells
    }

    /// The place behind the last row, if they follow one another.
    fn end(&self) -> u16 {
        u16::try_from(self.len()).unwrap_or(u16::MAX)
    }

    /// Does something with rows: with that in the first of two places, and maybe with that in the second. `numbers` are
    /// those of the row that is put in, if one is, and `cells` how many there can be all together.
    ///
    /// It says which places have to be looked at to know what has changed, or nothing if nothing has.
    pub(crate) fn handle(
        &mut self,
        what: Handling,
        (first, second): (u16, u16),
        numbers: Option<Vec<i64>>,
        cells: usize,
        shuffle: impl FnOnce(&mut Vec<TableRow>),
    ) -> Option<Vec<u16>> {
        if !what.is_for(self.layout.rows) {
            return None;
        }
        let new = match numbers {
            Some(numbers) if numbers.len() == self.layout.columns.len() => {
                Some(TableRow::new(numbers))
            }
            _ if what.takes_numbers() => return None,
            _ => None,
        };
        if what == Handling::Clear {
            let touched: Vec<u16> = self.rows.keys().copied().collect();
            self.rows.clear();
            return (!touched.is_empty()).then_some(touched);
        }
        match self.layout.rows {
            Rows::Listed => self.handle_listed(what, (first, second), new, cells, shuffle),
            Rows::Placed => self.handle_placed(what, (first, second), new, cells),
        }
    }

    fn handle_listed(
        &mut self,
        what: Handling,
        (first, second): (u16, u16),
        new: Option<TableRow>,
        cells: usize,
        shuffle: impl FnOnce(&mut Vec<TableRow>),
    ) -> Option<Vec<u16>> {
        let end = self.end();
        let is_there = |place: u16| place < end;
        match what {
            Handling::Append | Handling::Insert => {
                let place = if what == Handling::Append { end } else { first };
                if place > end || !self.has_room(cells) {
                    return None;
                }
                self.put_in(place, new?);
                Some((place..=end).collect())
            }
            Handling::Replace if is_there(first) => {
                self.rows.insert(first, new?);
                Some(vec![first])
            }
            Handling::Remove | Handling::RemoveFirst | Handling::RemoveLast => {
                let place = match what {
                    Handling::RemoveFirst => 0,
                    Handling::RemoveLast => end.checked_sub(1)?,
                    _ => first,
                };
                self.take_out(place)?;
                Some((place..end).collect())
            }
            Handling::Swap | Handling::Move
                if is_there(first) && is_there(second) && first != second =>
            {
                if what == Handling::Swap {
                    self.swap(first, second);
                    return Some(vec![first, second]);
                }
                let row = self.take_out(first)?;
                self.put_in(second, row);
                Some((first.min(second)..=first.max(second)).collect())
            }
            Handling::Shuffle => {
                let ids =
                    |rows: &[TableRow]| -> Vec<RowId> { rows.iter().map(TableRow::id).collect() };
                let mut rows: Vec<TableRow> =
                    std::mem::take(&mut self.rows).into_values().collect();
                let before = ids(&rows);
                shuffle(&mut rows);
                let is_same = ids(&rows) == before;
                self.rows = (0..).zip(rows).collect();
                (!is_same).then(|| (0..end).collect())
            }
            _ => None,
        }
    }

    fn handle_placed(
        &mut self,
        what: Handling,
        (first, second): (u16, u16),
        new: Option<TableRow>,
        cells: usize,
    ) -> Option<Vec<u16>> {
        let is_place = |place: u16| place < self.layout.most;
        match what {
            Handling::Replace if is_place(first) => {
                if !self.rows.contains_key(&first) && !self.has_room(cells) {
                    return None;
                }
                self.rows.insert(first, new?);
                Some(vec![first])
            }
            Handling::Empty => self.rows.remove(&first).map(|_| vec![first]),
            Handling::Swap if is_place(first) && is_place(second) && first != second => {
                let is_any = self.rows.contains_key(&first) || self.rows.contains_key(&second);
                self.swap(first, second);
                is_any.then(|| vec![first, second])
            }
            _ => None,
        }
    }

    /// Puts a row in where another is, which moves on with all behind it.
    fn put_in(&mut self, place: u16, row: TableRow) {
        let later = self.rows.split_off(&place);
        self.rows.insert(place, row);
        let moved = later.into_iter().map(|(place, row)| (place + 1, row));
        self.rows.extend(moved);
    }

    /// Takes a row out. All behind it move up.
    fn take_out(&mut self, place: u16) -> Option<TableRow> {
        let row = self.rows.remove(&place)?;
        let later = self.rows.split_off(&place);
        let moved = later.into_iter().map(|(place, row)| (place - 1, row));
        self.rows.extend(moved);
        Some(row)
    }

    fn swap(&mut self, first: u16, second: u16) {
        let rows = [first, second].map(|place| self.rows.remove(&place));
        for (place, row) in [second, first].into_iter().zip(rows) {
            if let Some(row) = row {
                self.rows.insert(place, row);
            }
        }
    }

    /// Does something with a number. If there is no row there one is put in for it, but only if the number is just set,
    /// and at the end if rows follow one another.
    ///
    /// It is nothing if there is no such place or column, or if nothing has changed.
    pub(crate) fn change(
        &mut self,
        (place, column): (u16, i32),
        (operation, by): (Operation, i64),
        cells: usize,
        chance: impl FnOnce(u64) -> i64,
    ) -> Option<Exchange> {
        let position = self.layout.position(column)?;
        if place >= self.layout.most {
            return None;
        }
        let is_new = !self.rows.contains_key(&place);
        if is_new {
            let is_next = self.layout.rows == Rows::Placed || place == self.end();
            if operation != Operation::Set || !is_next || !self.has_room(cells) {
                return None;
            }
        }
        let columns = self.layout.columns.len();
        let row = self.rows.entry(place);
        let row = row.or_insert_with(|| TableRow::new(vec![0; columns]));
        let number = row.numbers.get_mut(position)?;
        let before = *number;
        let after = operation.apply_in_table(before, by, chance);
        *number = after;
        (is_new || before != after).then_some(Exchange {
            row: place,
            before,
            after,
        })
    }

    /// The same table laid out otherwise, if it [fits](Layout::fits_in) that. Columns it did not have are all zero.
    pub(crate) fn recast(&self, layout: &Arc<Layout>) -> Self {
        let recast = |row: &TableRow| {
            let columns = layout.columns.iter();
            let numbers = columns.map(|column| self.number(row, column.number).unwrap_or_default());
            TableRow {
                id: row.id,
                numbers: numbers.collect(),
            }
        };
        Self {
            layout: Arc::clone(layout),
            rows: self
                .rows()
                .map(|(place, row)| (place, recast(row)))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::Column;
    use super::{Exchange, Handling, Layout, Operation, Rows, StoredRows, Table};

    /// A table for four rows, with columns 1 and 2 if it `has_columns`.
    fn table(rows: Rows, has_columns: bool) -> Table {
        let columns = if has_columns { 1..=2 } else { 1..=1 };
        let columns = columns.map(|number| Column {
            number,
            name: format!("c{number}"),
        });
        Table::new(Arc::new(Layout {
            has_columns,
            rows,
            most: 4,
            columns: columns.collect(),
            next: 3,
        }))
    }

    fn numbers(table: &Table) -> Vec<(u16, i64)> {
        let rows = table.rows();
        rows.filter_map(|(place, row)| Some((place, table.number(row, Column::ONLY)?)))
            .collect()
    }

    fn handle(
        table: &mut Table,
        what: Handling,
        places: (u16, u16),
        number: Option<i64>,
    ) -> Option<Vec<u16>> {
        let turn = |rows: &mut Vec<_>| rows.reverse();
        table.handle(what, places, number.map(|number| vec![number]), 100, turn)
    }

    #[test]
    fn rows_in_a_list_move_up_and_on() {
        let mut list = table(Rows::Listed, false);
        for number in [10, 20, 30] {
            handle(&mut list, Handling::Append, (0, 0), Some(number));
        }
        let touched = handle(&mut list, Handling::Insert, (1, 0), Some(15));
        assert_eq!(touched, Some(vec![1, 2, 3]));
        assert_eq!(numbers(&list), [(0, 10), (1, 15), (2, 20), (3, 30)]);
        assert_eq!(handle(&mut list, Handling::Append, (0, 0), Some(1)), None);

        assert_eq!(
            handle(&mut list, Handling::Move, (0, 2), None),
            Some(vec![0, 1, 2])
        );
        assert_eq!(numbers(&list), [(0, 15), (1, 20), (2, 10), (3, 30)]);
        handle(&mut list, Handling::RemoveFirst, (0, 0), None);
        handle(&mut list, Handling::RemoveLast, (0, 0), None);
        assert_eq!(numbers(&list), [(0, 20), (1, 10)]);
        handle(&mut list, Handling::Shuffle, (0, 0), None);
        assert_eq!(numbers(&list), [(0, 10), (1, 20)]);
        assert_eq!(handle(&mut list, Handling::Remove, (2, 0), None), None);
        assert_eq!(handle(&mut list, Handling::Empty, (0, 0), None), None);
        let cleared = handle(&mut list, Handling::Clear, (0, 0), None);
        assert_eq!(cleared, Some(vec![0, 1]));
        assert_eq!(handle(&mut list, Handling::Clear, (0, 0), None), None);
        assert_eq!(handle(&mut list, Handling::RemoveLast, (0, 0), None), None);
    }

    #[test]
    fn rows_with_a_place_stay_there() {
        let mut slots = table(Rows::Placed, false);
        assert_eq!(handle(&mut slots, Handling::Append, (0, 0), Some(1)), None);
        handle(&mut slots, Handling::Replace, (3, 0), Some(7));
        let swapped = handle(&mut slots, Handling::Swap, (3, 1), None);
        assert_eq!(swapped, Some(vec![3, 1]));
        assert_eq!(numbers(&slots), [(1, 7)]);
        assert_eq!(handle(&mut slots, Handling::Swap, (0, 2), None), None);
        assert_eq!(handle(&mut slots, Handling::Empty, (0, 0), None), None);
        assert_eq!(
            handle(&mut slots, Handling::Empty, (1, 0), None),
            Some(vec![1])
        );
        assert!(slots.is_empty());
    }

    #[test]
    fn a_number_can_only_be_set_where_there_is_none() {
        let mut list = table(Rows::Listed, true);
        let mut change =
            |place, column, operation, by| list.change((place, column), (operation, by), 6, |_| 0);
        assert_eq!(change(0, 2, Operation::Add, 5), None);
        assert_eq!(change(1, 2, Operation::Set, 5), None);
        assert_eq!(change(0, 3, Operation::Set, 5), None);
        let set = |before, after| {
            Some(Exchange {
                row: 0,
                before,
                after,
            })
        };
        assert_eq!(change(0, 2, Operation::Set, 0), set(0, 0));
        assert_eq!(change(0, 2, Operation::Set, 0), None);
        assert_eq!(change(0, 2, Operation::Add, 5), set(0, 5));
        assert!(change(1, 1, Operation::Set, 1).is_some());
        assert!(change(2, 1, Operation::Set, 1).is_some());
        assert_eq!(change(3, 1, Operation::Set, 1), None, "there is no room");
    }

    #[test]
    fn a_row_is_known_wherever_it_goes() {
        let mut list = table(Rows::Listed, false);
        for number in [10, 20] {
            handle(&mut list, Handling::Append, (0, 0), Some(number));
        }
        let id = list.row(1).map(super::TableRow::id);
        handle(&mut list, Handling::Swap, (0, 1), None);
        assert_eq!(id.and_then(|id| list.place_of(id)), Some(0));
        list.change((0, 1), (Operation::Set, 5), 9, |_| 0);
        assert_eq!(id.and_then(|id| list.place_of(id)), Some(0));
        handle(&mut list, Handling::Replace, (0, 0), Some(5));
        assert_eq!(id.and_then(|id| list.place_of(id)), None);
    }

    #[test]
    fn a_table_that_does_not_fit_is_none() {
        let stored = |mode: Rows, length, rows: &[(i32, i32)]| {
            let rows = rows
                .iter()
                .map(|&(place, column)| (place, vec![(column, 5)]));
            let rows = StoredRows {
                length,
                rows: rows.collect(),
            };
            let layout = Arc::clone(table(mode, false).layout());
            Table::stored(layout, rows, 3).map(|table| numbers(&table))
        };
        assert_eq!(
            stored(Rows::Listed, 2, &[(1, 1)]),
            Some(vec![(0, 0), (1, 5)])
        );
        assert_eq!(stored(Rows::Listed, 1, &[(1, 1)]), None);
        assert_eq!(stored(Rows::Listed, 1, &[(0, 2)]), None);
        assert_eq!(
            stored(Rows::Listed, 4, &[]),
            None,
            "more than three numbers"
        );
        assert_eq!(stored(Rows::Listed, 5, &[]), None);
        assert_eq!(stored(Rows::Placed, 0, &[(3, 1)]), Some(vec![(3, 5)]));
        assert_eq!(stored(Rows::Placed, 1, &[]), None);
        assert_eq!(stored(Rows::Placed, 0, &[(4, 1)]), None);
    }

    #[test]
    fn only_places_with_another_row_are_unlike() {
        let mut before = table(Rows::Listed, false);
        for number in [1, 2, 2, 3] {
            handle(&mut before, Handling::Append, (0, 0), Some(number));
        }
        let mut now = before.clone();
        assert_eq!(now.places_unlike(&before), [0_u16; 0]);
        handle(&mut now, Handling::Remove, (1, 0), None);
        assert_eq!(
            now.places_unlike(&before),
            [2, 3],
            "a 2 took the place of a 2"
        );
        assert_eq!(before.places_unlike(&now), [2, 3]);
    }
}
