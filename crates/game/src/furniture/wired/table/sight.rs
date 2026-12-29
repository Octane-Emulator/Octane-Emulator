//! A page of what is in a table, as the creator tools show it.

use std::borrow::Cow;

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

use super::{Column, Layout, Rows, Table, written};
use crate::furniture::ItemId;
use crate::furniture::wired::variable::{Holder, Naming, Trimmings};

/// How many places there are on a page unless somebody says so, and how many there can be.
const USUAL_SIZE: i32 = 25;
const MOST_ON_A_PAGE: i32 = 50;

/// Which way of writing it down this is.
const VERSION: i32 = 1;

/// Whose table is looked at, and which page of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Sight<'a> {
    /// What sort of thing has it.
    pub(crate) holder: Holder,
    /// The number somebody has asked for it by.
    pub(crate) asked: i32,
    /// The number it has, which for a room is that of the one it is kept in.
    pub(crate) owner: i32,
    /// The box that makes the variable.
    pub(crate) variable: ItemId,
    /// What the variable is called.
    pub(crate) name: &'a str,
    /// Whether it is another room's.
    pub(crate) is_borrowed: bool,
    /// Whether it can be changed.
    pub(crate) is_written: bool,
    /// Which page, counted from nothing.
    pub(crate) page: i32,
    /// How many places there are to be on one.
    pub(crate) size: i32,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct SightText<'a> {
    protocol_version: i32,
    requested_owner_type: &'static str,
    requested_owner_id: i32,
    owner_id: i32,
    has_array: bool,
    definition: LayoutText<'a>,
    logical_length: usize,
    occupied_count: usize,
    page: usize,
    page_size: usize,
    page_count: usize,
    start_index: usize,
    end_index: usize,
    total_indexes: usize,
    entries: Vec<PlaceText>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LayoutText<'a> {
    item_id: i32,
    variable_type: i32,
    name: &'a str,
    value_shape: &'static str,
    array_format: &'static str,
    array_mode: &'static str,
    max_entries: u16,
    schema_version: i32,
    inspectable: bool,
    referenced: bool,
    writable: bool,
    fields: Vec<ColumnText<'a>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ColumnText<'a> {
    id: i32,
    name: Cow<'a, str>,
    order: i32,
    text_connected: bool,
}

/// A place in a table. Its numbers are written as texts, for they can be longer than a client counts.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaceText {
    index: usize,
    occupied: bool,
    values: ByColumn,
    connected_text: ByColumn,
}

/// Something of each column, in the order they stand.
#[derive(Debug, Default)]
struct ByColumn(Vec<(i32, String)>);

impl Serialize for ByColumn {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(self.0.len()))?;
        for (column, what) in &self.0 {
            map.serialize_entry(column, what)?;
        }
        map.end()
    }
}

impl Sight<'_> {
    /// What is written of it, `table` being what is there, if anything is, and `trimmings` what lies with the variable.
    pub(crate) fn text(
        &self,
        layout: &Layout,
        table: Option<&Table>,
        trimmings: &Trimmings<'_>,
    ) -> String {
        let length = table.map_or(0, Table::len);
        let names = |column: &Column| trimmings.naming_in(layout, column.number);
        let names: Vec<(i32, Naming<'_>)> = layout
            .columns
            .iter()
            .map(|column| (column.number, names(column)))
            .collect();

        let is_listed = layout.rows == Rows::Listed;
        let places = match table {
            Some(_) if !is_listed => layout.most.into(),
            _ => length,
        };
        let size = match self.size {
            ..=0 => USUAL_SIZE,
            size => size.min(MOST_ON_A_PAGE),
        };
        let size = usize::try_from(size).unwrap_or(1);
        let pages = places.div_ceil(size).max(1);
        let page = usize::try_from(self.page).unwrap_or(0).min(pages - 1);
        let first = page * size;
        let end = places.min(first + size);
        let entries = (first..end).map(|place| {
            let place_there = u16::try_from(place).ok();
            let row = table.and_then(|table| Some((table, table.row(place_there?)?)));
            let numbers: Vec<(i32, i64)> = row
                .map(|(table, row)| table.numbers(row).collect())
                .unwrap_or_default();
            let called = numbers.iter().filter_map(|&(column, number)| {
                let (_, naming) = names.iter().find(|(own, _)| *own == column)?;
                naming.is_there().then(|| (column, naming.name_of(number)))
            });
            PlaceText {
                index: place,
                occupied: row.is_some(),
                connected_text: ByColumn(called.collect()),
                values: ByColumn(
                    numbers
                        .iter()
                        .map(|&(column, number)| (column, number.to_string()))
                        .collect(),
                ),
            }
        });
        written(&SightText {
            protocol_version: VERSION,
            requested_owner_type: match self.holder {
                Holder::Furni => "furni",
                Holder::User => "user",
                Holder::Room | Holder::Context => "room",
            },
            requested_owner_id: self.asked,
            owner_id: self.owner,
            has_array: table.is_some(),
            definition: self.definition(layout, &names),
            logical_length: if is_listed { length } else { 0 },
            occupied_count: length,
            page,
            page_size: size,
            page_count: pages,
            start_index: first,
            end_index: end,
            total_indexes: places,
            entries: entries.collect(),
        })
    }

    fn definition<'l>(&'l self, layout: &'l Layout, names: &[(i32, Naming<'_>)]) -> LayoutText<'l> {
        let [value_shape, array_format, array_mode] = Layout::words(Some(layout));
        let columns = (0..).zip(layout.columns.iter().zip(names));
        LayoutText {
            item_id: self.variable.get(),
            variable_type: self.holder.number_on_a_table(),
            name: self.name,
            value_shape,
            array_format,
            array_mode,
            max_entries: layout.most,
            schema_version: VERSION,
            inspectable: self.holder != Holder::Context,
            referenced: self.is_borrowed,
            writable: self.is_written,
            fields: columns
                .map(|(order, (column, (_, naming)))| ColumnText {
                    id: column.number,
                    name: Cow::Borrowed(&column.name),
                    order,
                    text_connected: naming.is_there(),
                })
                .collect(),
        }
    }
}
