//! What becomes of tables, and waiting for it.

use serde::{Deserialize, Serialize};

use super::{Exchange, Handling};

/// What has become of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TableChange {
    /// Rows were handled.
    Handled(Handling),
    /// A number has changed.
    Number,
    /// Something has got the table.
    Created,
}

impl TableChange {
    /// The number the client knows it by.
    const fn number(self) -> i64 {
        match self {
            Self::Handled(Handling::Append) => 1,
            Self::Handled(Handling::Insert) => 2,
            Self::Handled(Handling::Remove | Handling::RemoveFirst | Handling::RemoveLast) => 3,
            Self::Handled(Handling::Empty) => 4,
            Self::Handled(Handling::Replace) => 5,
            Self::Handled(Handling::Move) => 6,
            Self::Number => 7,
            Self::Handled(Handling::Clear) => 9,
            Self::Created => 10,
            Self::Handled(Handling::Swap) => 11,
            Self::Handled(Handling::Shuffle) => 12,
        }
    }

    /// What a trigger has to wait for to hear of it.
    const fn option(self) -> i32 {
        match self {
            Self::Created => TableWatch::CREATED,
            Self::Handled(Handling::Append) => 1 << 2,
            Self::Handled(Handling::Insert) => 1 << 3,
            Self::Handled(Handling::Remove | Handling::RemoveFirst | Handling::RemoveLast) => {
                1 << 4
            }
            Self::Handled(Handling::Empty) => 1 << 5,
            Self::Handled(Handling::Replace) => 1 << 6,
            Self::Handled(Handling::Move) => 1 << 7,
            Self::Handled(Handling::Swap) => 1 << 8,
            Self::Number => 1 << 9,
            Self::Handled(Handling::Clear) => 1 << 11,
            Self::Handled(Handling::Shuffle) => 1 << 12,
        }
    }
}

/// What has become of a table, with all there is to know of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct TableNews {
    change: TableChange,
    /// The row it is about, and where a row came from and has gone, if it has gone anywhere.
    row: Option<u16>,
    way: Option<(u16, u16)>,
    /// The column of a number that has changed, and what it was and is.
    number: Option<(i32, i64, i64)>,
    /// How many rows there were, and are.
    lengths: (usize, usize),
}

impl TableNews {
    /// Something has got the table.
    pub(crate) const fn created() -> Self {
        Self {
            change: TableChange::Created,
            row: None,
            way: None,
            number: None,
            lengths: (0, 0),
        }
    }

    /// A number in some column has changed.
    pub(crate) const fn number(
        column: i32,
        Exchange { row, before, after }: Exchange,
        lengths: (usize, usize),
    ) -> Self {
        Self {
            change: TableChange::Number,
            row: Some(row),
            way: None,
            number: Some((column, before, after)),
            lengths,
        }
    }

    /// Something was done with the rows in some places.
    pub(crate) fn handled(
        what: Handling,
        (first, second): (u16, u16),
        lengths: (usize, usize),
    ) -> Self {
        let before = u16::try_from(lengths.0).unwrap_or(u16::MAX);
        Self {
            change: TableChange::Handled(what),
            row: match what {
                Handling::Append => Some(before),
                Handling::RemoveFirst => Some(0),
                Handling::RemoveLast => before.checked_sub(1),
                Handling::Move => Some(second),
                Handling::Clear | Handling::Shuffle => None,
                _ => Some(first),
            },
            way: matches!(what, Handling::Move | Handling::Swap).then_some((first, second)),
            number: None,
            lengths,
        }
    }

    /// What there is to know of it by some name, if there is anything.
    pub(crate) fn fact(&self, name: &str) -> Option<i64> {
        const NONE: i64 = -1;
        let place = |place: Option<u16>| place.map_or(NONE, i64::from);
        let length = |length: usize| i64::try_from(length).unwrap_or(i64::MAX);
        Some(match name {
            "@array.change_type" => self.change.number(),
            "@array.index" => place(self.row),
            "@array.source_index" => place(self.way.map(|(from, _)| from)),
            "@array.destination_index" => place(self.way.map(|(_, to)| to)),
            "@array.field_index" => self.number.map_or(NONE, |(column, ..)| column.into()),
            "@array.old_value" => self.number?.1,
            "@array.new_value" => self.number?.2,
            "@array.old_length" => length(self.lengths.0),
            "@array.new_length" => length(self.lengths.1),
            _ => return None,
        })
    }
}

/// What a trigger waits for if it waits for a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TableWatch {
    /// Any of what can become of it, by the client's numbers. If it only says that something is to change, anything
    /// that does will do.
    options: i32,
    /// The column of the number that has to change, or zero for any.
    #[serde(rename = "fieldId")]
    column: i32,
}

impl Default for TableWatch {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl TableWatch {
    /// That something gets the table, and that it changes in any way.
    pub const CREATED: i32 = 1;
    /// See [`CREATED`](Self::CREATED).
    pub const CHANGED: i32 = 1 << 1;
    /// That there are more or fewer rows than before.
    pub const LENGTH: i32 = 1 << 10;

    /// All that says more than that it changes.
    const SPECIFIC: i32 = 0b1_1111_1111_1100;

    /// Waiting for these. If there are none it is for the usual ones.
    #[must_use]
    pub const fn new(options: i32, column: i32) -> Self {
        Self {
            options: if options == 0 {
                Self::CREATED | Self::CHANGED
            } else {
                options
            },
            column: if column > 0 { column } else { 0 },
        }
    }

    /// What somebody has typed, as it is kept.
    pub(in crate::furniture::wired) fn typed(text: &str) -> Self {
        let typed: Self = serde_json::from_str(text).unwrap_or_default();
        Self {
            column: typed.column.max(0),
            ..typed
        }
    }

    /// What it waits for, by the client's numbers.
    #[must_use]
    pub const fn options(self) -> i32 {
        self.options
    }

    /// The column of the number that has to change, or zero for any.
    #[must_use]
    pub const fn column(self) -> i32 {
        self.column
    }

    /// Whether it waits for anything at all.
    pub(in crate::furniture::wired) const fn waits(self) -> bool {
        self.options & (Self::CREATED | Self::CHANGED | Self::SPECIFIC) != 0
    }

    /// Whether it waits for this.
    pub(crate) fn awaits(self, news: &TableNews) -> bool {
        let has = |option: i32| self.options & option != 0;
        if news.change == TableChange::Created {
            return has(Self::CREATED);
        }
        if !has(Self::CHANGED) {
            return false;
        }
        let is_any_column = self.column == 0;
        let is_its_column = news.number.is_none_or(|(column, ..)| column == self.column);
        !has(Self::SPECIFIC)
            || (has(Self::LENGTH) && news.lengths.0 != news.lengths.1)
            || (has(news.change.option()) && (is_any_column || is_its_column))
    }
}

#[cfg(test)]
mod tests {
    use super::{Exchange, Handling, TableNews, TableWatch};

    #[test]
    fn a_trigger_hears_of_what_it_waits_for() {
        let number = Exchange {
            row: 3,
            before: 1,
            after: 2,
        };
        let number = TableNews::number(2, number, (4, 4));
        let appended = TableNews::handled(Handling::Append, (0, 0), (4, 5));
        let hears = |options, column| {
            let watch = TableWatch::new(options, column);
            [&number, &appended, &TableNews::created()].map(|news| watch.awaits(news))
        };
        assert_eq!(hears(0, 0), [true, true, true]);
        assert_eq!(hears(TableWatch::CREATED, 0), [false, false, true]);
        assert_eq!(hears(TableWatch::CHANGED | 1 << 9, 0), [true, false, false]);
        assert_eq!(
            hears(TableWatch::CHANGED | 1 << 9, 1),
            [false, false, false]
        );
        assert_eq!(hears(TableWatch::CHANGED | 1 << 9, 2), [true, false, false]);
        let length = TableWatch::CHANGED | TableWatch::LENGTH;
        assert_eq!(hears(length, 0), [false, true, false]);
        assert_eq!(hears(1 << 9, 0), [false, false, false]);
    }

    #[test]
    fn there_is_something_to_know_of_what_has_changed() {
        let moved = TableNews::handled(Handling::Move, (1, 4), (6, 6));
        let facts = ["change_type", "index", "source_index", "destination_index"];
        let facts = facts.map(|name| moved.fact(&format!("@array.{name}")));
        assert_eq!(facts, [Some(6), Some(4), Some(1), Some(4)]);
        assert_eq!(moved.fact("@array.old_value"), None);
        let cleared = TableNews::handled(Handling::Clear, (0, 0), (6, 0));
        assert_eq!(cleared.fact("@array.index"), Some(-1));
        assert_eq!(cleared.fact("@array.field_index"), Some(-1));
        assert_eq!(cleared.fact("@array.old_length"), Some(6));
    }
}
