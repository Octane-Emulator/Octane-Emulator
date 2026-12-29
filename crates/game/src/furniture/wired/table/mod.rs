//! Variables that are whole tables of numbers.
//!
//! A box that makes a variable can have it be a table instead of a number. The table is [laid out](Layout) by whoever
//! sets the box: it has one column or up to eight that have names, and its rows either follow one another or each have
//! a place of their own. Whatever has such a variable has a [table](Table) with rows of its own.
//!
//! Boxes say where in a table something is by an [`Address`], and what a number is by an [`Amount`]. Either can go by
//! another variable, or by a row that an extra has [marked](Bookmark).

mod address;
mod cells;
mod layout;
mod news;
mod reckoning;
mod rows;
mod sight;
mod tasks;
mod text;

pub use address::{Address, Amount, Criterion, Named};
pub use cells::{Cells, ChangeCells, CompareCells, OneCell, RowCell};
pub use layout::{Column, Description, Layout, LayoutFault, Rows};
pub(crate) use news::TableNews;
pub use news::TableWatch;
pub(crate) use rows::Exchange;
pub use rows::{RowId, StoredRows, Table, TableRow};
pub(crate) use sight::Sight;
pub use tasks::{Bookmark, Handling, Owned, Share, State, Survey, Upkeep, Which};
pub(in crate::furniture::wired) use text::{Listing, written};

/// How much there may be of tables in a hotel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableLimits {
    /// How many rows a table can be laid out for.
    pub rows: u16,
    /// How many numbers there can be in one.
    pub cells: usize,
    /// How many tables an effect or a condition can be about. If there are more it is about none.
    pub tables: usize,
}

impl TableLimits {
    /// The most any hotel can have of each.
    const MOST: Self = Self {
        rows: Layout::MOST_ROWS,
        cells: 16_384,
        tables: 50,
    };

    /// The same as far as there can be so much, and at least one of each.
    #[must_use]
    pub fn settled(self) -> Self {
        Self {
            rows: self.rows.clamp(1, Self::MOST.rows),
            cells: self.cells.clamp(1, Self::MOST.cells),
            tables: self.tables.clamp(1, Self::MOST.tables),
        }
    }
}

impl Default for TableLimits {
    fn default() -> Self {
        Self {
            cells: 4_096,
            ..Self::MOST
        }
    }
}

/// Whether something is a row that an extra has marked, or a number in it, by the name of that: `row.column`, or
/// `@array.row.column` as the older of the two.
pub(crate) fn is_marked(name: &str) -> bool {
    mark_and_column(name).is_some()
}

/// The name of the mark in such a name, and what of the row is meant.
pub(crate) fn mark_and_column(name: &str) -> Option<(&str, &str)> {
    const PREFIX: &str = "@array.";
    let has_prefix = name
        .get(..PREFIX.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(PREFIX));
    let rest = if has_prefix {
        name.get(PREFIX.len()..)?
    } else {
        name
    };
    let (mark, column) = rest.split_once('.')?;
    (Column::is_name(mark) && Column::is_name(column)).then_some((mark, column))
}

#[cfg(test)]
mod tests {
    use super::{TableLimits, mark_and_column};

    #[test]
    fn a_marked_row_goes_by_two_names() {
        assert_eq!(mark_and_column("best.points"), Some(("best", "points")));
        assert_eq!(
            mark_and_column("@Array.best.found"),
            Some(("best", "found"))
        );
        assert_eq!(mark_and_column("@array.index"), None);
        assert_eq!(mark_and_column("@event.link"), None);
        assert_eq!(mark_and_column("a.b.c"), None);
        assert_eq!(mark_and_column(&format!("a.{}", "b".repeat(41))), None);
    }

    #[test]
    fn a_hotel_has_at_least_one_of_everything() {
        let none = TableLimits {
            rows: 0,
            cells: 0,
            tables: 900,
        };
        let settled = none.settled();
        assert_eq!((settled.rows, settled.cells, settled.tables), (1, 1, 50));
    }
}
