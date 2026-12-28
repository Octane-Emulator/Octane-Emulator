//! How a table is laid out.

use serde::{Deserialize, Serialize};

/// The word that says that a variable is a table, and the one that says it is not.
const TABLE: &str = "array";
const SINGLE: &str = "single";

/// The words for how many columns there are, and for how rows lie.
const ONE_COLUMN: &str = "simple";
const COLUMNS: &str = "record";
const LISTED: &str = "list";
const PLACED: &str = "slots";

/// The names no column can have, for they stand for something about the row.
const RESERVED: [&str; 4] = ["found", "index", "length", "occupied"];

/// How the rows of a table lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rows {
    /// One after the other. If one is taken out those behind it move up.
    #[default]
    Listed,
    /// Each in a place of its own, any of which can be empty.
    Placed,
}

/// A column of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Column {
    /// The number it is known by, whatever it is called and wherever it stands.
    pub number: i32,
    /// What it is called.
    pub name: String,
}

impl Column {
    /// The only column of a table that has just one.
    pub const ONLY: i32 = 1;

    /// The longest name one can have.
    pub(super) const LONGEST_NAME: usize = 40;

    /// The highest number one can have.
    const LAST: i32 = 1_000_000;

    fn only() -> Self {
        Self {
            number: Self::ONLY,
            name: "value".to_owned(),
        }
    }

    /// Whether a column can be called this, and a variable for a marked row.
    pub(super) fn is_name(name: &str) -> bool {
        let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
        (1..=Self::LONGEST_NAME).contains(&name.len()) && name.bytes().all(is_plain)
    }
}

/// How a table is laid out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// Whether its columns have names. If not it has only one.
    pub has_columns: bool,
    /// How its rows lie.
    pub rows: Rows,
    /// How many rows there is room for.
    pub most: u16,
    /// Its columns, in the order they stand.
    pub columns: Vec<Column>,
    /// The number the next column gets that is added.
    pub(super) next: i32,
}

/// Why a table cannot be laid out like that.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutFault {
    /// It has no rows at all, or more than this.
    Rows(u16),
    /// It is written down in a way nobody here knows.
    Version,
    /// It has no columns, or too many.
    Columns,
    /// A column has a number that is none, or that another has.
    Number,
    /// The name of one is none.
    Name,
    /// This name stands for something else.
    Reserved(String),
    /// Two have the same name.
    Twice,
    /// The next column would get a number that is taken, or none.
    Next,
    /// Something has a number of the variable that is to be a table now.
    HasNumbers,
    /// There are too many rows in some table for so many columns.
    TooManyCells,
    /// There is something in the tables that would not fit.
    HasRows,
    /// The same, where they would last longer than now, or not as long.
    HasRowsThatLast,
}

impl LayoutFault {
    /// What whoever has laid it out is told.
    pub(in crate::furniture::wired) fn text(&self) -> String {
        match self {
            Self::Rows(most) => return format!("Maximum entries must be between 1 and {most}."),
            Self::Reserved(name) => return format!("Array field name '{name}' is reserved."),
            Self::Version => "Unsupported array schema version.",
            Self::Columns => "Record arrays require between 1 and 8 fields.",
            Self::Number => "Array field IDs must be unique and between 1 and 1000000.",
            Self::Name => "Array field names must be 1-40 letters, numbers, or underscores.",
            Self::Twice => "Array field names must be unique.",
            Self::Next => "Array field ID sequence is invalid.",
            Self::HasNumbers => {
                "Remove existing scalar assignments before converting this variable into an array."
            }
            Self::TooManyCells => {
                "Adding these fields would exceed the populated-data safety limit. Clear array entries first."
            }
            Self::HasRows => {
                "Clear every stored array value before changing its shape, fields, or maximum size."
            }
            Self::HasRowsThatLast => {
                "Clear every stored array value before changing its persistence setting."
            }
        }
        .to_owned()
    }
}

impl Layout {
    /// The most rows any table can have room for.
    pub const MOST_ROWS: u16 = 2_048;

    /// The most columns one can have.
    pub const MOST_COLUMNS: usize = 8;

    /// Which way of writing it down this is.
    const VERSION: i32 = 1;

    /// The table a description is of, if it is one of a table, where one can have room for so many rows.
    ///
    /// # Errors
    ///
    /// The [`LayoutFault`] if no table can be laid out like that.
    pub fn described(from: &Description, most: u16) -> Result<Option<Self>, LayoutFault> {
        if !from.is_table() {
            return Ok(None);
        }
        let most = most.clamp(1, Self::MOST_ROWS);
        let rows = u16::try_from(from.max_entries).ok();
        let rows = rows.filter(|rows| (1..=most).contains(rows));
        let room = rows.ok_or(LayoutFault::Rows(most))?;
        if !matches!(from.schema_version, 0 | Self::VERSION) {
            return Err(LayoutFault::Version);
        }
        let rows = if from.array_mode.eq_ignore_ascii_case(PLACED) {
            Rows::Placed
        } else {
            Rows::Listed
        };
        let has_columns = from.array_format.eq_ignore_ascii_case(COLUMNS);
        let (columns, next) = if has_columns {
            columns(&from.fields, from.next_field_id)?
        } else {
            (vec![Column::only()], Column::ONLY + 1)
        };
        Ok(Some(Self {
            has_columns,
            rows,
            most: room,
            columns,
            next,
        }))
    }

    /// Where a column stands, if there is one with this number.
    #[must_use]
    pub fn position(&self, column: i32) -> Option<usize> {
        self.columns.iter().position(|own| own.number == column)
    }

    /// Whether there is a column with this number.
    #[must_use]
    pub fn has(&self, column: i32) -> bool {
        self.position(column).is_some()
    }

    /// The column that is called this, whichever letters are capitals.
    pub(crate) fn named(&self, name: &str) -> Option<&Column> {
        let mut columns = self.columns.iter();
        columns.find(|column| column.name.eq_ignore_ascii_case(name))
    }

    /// Whether another is laid out the same as far as anybody can tell from its tables.
    #[must_use]
    pub fn is_like(&self, other: &Self) -> bool {
        self.is_shaped_like(other) && self.most == other.most && self.columns == other.columns
    }

    /// Whether what is in a table like this can be in one like that as it is, with room for no fewer rows.
    pub(crate) fn fits_in(&self, other: &Self) -> bool {
        let has_all = self.columns.iter().all(|column| other.has(column.number));
        self.is_shaped_like(other) && self.most <= other.most && has_all
    }

    /// Whether there are as many columns, one or several, and the rows lie the same way.
    pub(crate) fn is_shaped_like(&self, other: &Self) -> bool {
        self.has_columns == other.has_columns && self.rows == other.rows
    }
}

/// The columns somebody wants, in their order, and the number the next would get.
fn columns(wanted: &[ColumnText], next: i32) -> Result<(Vec<Column>, i32), LayoutFault> {
    if !(1..=Layout::MOST_COLUMNS).contains(&wanted.len()) {
        return Err(LayoutFault::Columns);
    }
    let mut wanted: Vec<&ColumnText> = wanted.iter().collect();
    wanted.sort_by_key(|column| column.order);
    let mut columns: Vec<Column> = Vec::with_capacity(wanted.len());
    for ColumnText { id, name, .. } in wanted {
        let is_taken = columns.iter().any(|other| other.number == *id);
        if is_taken || !(1..=Column::LAST).contains(id) {
            return Err(LayoutFault::Number);
        }
        let name = name.trim_matches(|character| character <= ' ');
        if !Column::is_name(name) {
            return Err(LayoutFault::Name);
        }
        let is_it = |other: &str| other.eq_ignore_ascii_case(name);
        if RESERVED.into_iter().any(is_it) {
            return Err(LayoutFault::Reserved(name.to_owned()));
        }
        if columns.iter().any(|other| is_it(&other.name)) {
            return Err(LayoutFault::Twice);
        }
        columns.push(Column {
            number: *id,
            name: name.to_owned(),
        });
    }
    let last = columns.iter().map(|column| column.number).max();
    let last = last.unwrap_or_default();
    if last == Column::LAST || next > Column::LAST || (next > 0 && next <= last) {
        return Err(LayoutFault::Next);
    }
    Ok((columns, if next > 0 { next } else { last + 1 }))
}

/// What describes a variable, be it a table or not, as clients and the database have it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Description {
    /// What it is called.
    pub name: String,
    value_shape: String,
    array_format: String,
    array_mode: String,
    max_entries: i32,
    next_field_id: i32,
    fields: Vec<ColumnText>,
    schema_version: i32,
    /// How much there may be of tables in the hotel, which is only for clients to know.
    server_max_entries: u16,
    server_max_populated_cells: usize,
}

/// A column as it is written in one.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
struct ColumnText {
    id: i32,
    name: String,
    order: i32,
}

impl Default for Description {
    fn default() -> Self {
        Self {
            name: String::new(),
            value_shape: SINGLE.to_owned(),
            array_format: ONE_COLUMN.to_owned(),
            array_mode: LISTED.to_owned(),
            max_entries: 128,
            next_field_id: Column::ONLY + 1,
            fields: Vec::new(),
            schema_version: 0,
            server_max_entries: 0,
            server_max_populated_cells: 0,
        }
    }
}

impl Description {
    /// That of a variable that is only called something, and is no table.
    #[must_use]
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            ..Self::default()
        }
    }

    /// That of a table that is called this.
    #[must_use]
    pub fn of(name: &str, layout: &Layout) -> Self {
        let columns = (0..).zip(&layout.columns);
        let columns = columns.map(|(order, column)| ColumnText {
            id: column.number,
            name: column.name.clone(),
            order,
        });
        Self {
            name: name.to_owned(),
            value_shape: TABLE.to_owned(),
            array_format: layout.format().to_owned(),
            array_mode: layout.mode().to_owned(),
            max_entries: layout.most.into(),
            next_field_id: layout.next,
            fields: columns.collect(),
            schema_version: Layout::VERSION,
            ..Self::default()
        }
    }

    /// The same for clients, who are told how much there may be of tables.
    pub(in crate::furniture::wired) fn with_limits(self, limits: super::TableLimits) -> Self {
        Self {
            server_max_entries: limits.rows,
            server_max_populated_cells: limits.cells,
            ..self
        }
    }

    /// Whether it is that of a table.
    #[must_use]
    pub fn is_table(&self) -> bool {
        self.value_shape.eq_ignore_ascii_case(TABLE)
    }
}

/// The words for all of it, which boxes have on their forms as well.
impl Layout {
    pub(super) const fn format(&self) -> &'static str {
        if self.has_columns {
            COLUMNS
        } else {
            ONE_COLUMN
        }
    }

    pub(super) const fn mode(&self) -> &'static str {
        match self.rows {
            Rows::Listed => LISTED,
            Rows::Placed => PLACED,
        }
    }

    /// The words for a variable, which may be no table.
    pub(super) fn words(table: Option<&Self>) -> [&'static str; 3] {
        table.map_or([SINGLE, ONE_COLUMN, LISTED], |table| {
            [TABLE, table.format(), table.mode()]
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Description, Layout, LayoutFault, Rows};

    fn laid_out(text: &str, most: u16) -> Result<Option<Layout>, LayoutFault> {
        let description: Description = serde_json::from_str(text).unwrap_or_default();
        Layout::described(&description, most)
    }

    #[test]
    fn a_name_alone_is_no_table() {
        assert_eq!(laid_out(r#"{"name":"points"}"#, 10), Ok(None));
    }

    #[test]
    fn a_table_with_one_column_knows_what_that_is() {
        let table = laid_out(
            r#"{"valueShape":"Array","maxEntries":3,"arrayMode":"SLOTS"}"#,
            3,
        );
        let table = table.ok().flatten();
        assert!(table.is_some_and(|table| {
            table.has(1) && !table.has(2) && table.most == 3 && table.rows == Rows::Placed
        }));
        let too_many = laid_out(r#"{"valueShape":"array","maxEntries":4}"#, 3);
        assert_eq!(too_many, Err(LayoutFault::Rows(3)));
    }

    #[test]
    fn columns_come_in_their_order_and_keep_their_numbers() {
        let text = |fields: &str, next: i32| {
            format!(
                r#"{{"valueShape":"array","arrayFormat":"record","maxEntries":3,"nextFieldId":{next},"fields":[{fields}]}}"#
            )
        };
        let two = r#"{"id":4,"name":" b ","order":2},{"id":7,"name":"A","order":1}"#;
        let table = laid_out(&text(two, 0), 9).ok().flatten();
        let names = |table: &Layout| -> Vec<String> {
            table.columns.iter().map(|c| c.name.clone()).collect()
        };
        assert_eq!(
            table.as_ref().map(names),
            Some(vec!["A".into(), "b".into()])
        );
        assert_eq!(table.map(|table| table.next), Some(8));

        let fault = |fields: &str, next| laid_out(&text(fields, next), 9).err();
        assert_eq!(fault("", 0), Some(LayoutFault::Columns));
        assert_eq!(fault(two, 7), Some(LayoutFault::Next));
        assert_eq!(
            fault(r#"{"id":0,"name":"a"}"#, 0),
            Some(LayoutFault::Number)
        );
        assert_eq!(fault(r#"{"id":1,"name":"è"}"#, 0), Some(LayoutFault::Name));
        let reserved = LayoutFault::Reserved("Found".to_owned());
        assert_eq!(fault(r#"{"id":1,"name":"Found"}"#, 0), Some(reserved));
        let twice = r#"{"id":1,"name":"a"},{"id":2,"name":"A"}"#;
        assert_eq!(fault(twice, 0), Some(LayoutFault::Twice));
    }

    #[test]
    fn a_description_says_all_there_is_to_a_table() {
        let text = r#"{"valueShape":"array","arrayFormat":"record","arrayMode":"slots","maxEntries":3,"nextFieldId":9,"fields":[{"id":4,"name":"b","order":0}]}"#;
        let table = laid_out(text, 9).ok().flatten();
        let again = table.as_ref().map(|table| Description::of("x", table));
        let again = again.and_then(|again| Layout::described(&again, 9).ok().flatten());
        assert_eq!(again, table);
    }
}
