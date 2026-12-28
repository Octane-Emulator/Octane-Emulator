//! Reading a row by the names of its columns.

use mysql::prelude::FromValue;
use mysql::{Row, Value};

use super::StoreError;

/// A row, read a column at a time.
pub(crate) struct Columns(pub(crate) Row);

impl Columns {
    /// What a column holds.
    pub(crate) fn get<T: FromValue>(&mut self, column: &'static str) -> Result<T, StoreError> {
        self.0
            .take_opt(column)
            .ok_or_else(|| "there is none".to_owned())
            .and_then(|value| value.map_err(|error| error.to_string()))
            .map_err(|problem| StoreError::Column { column, problem })
    }

    /// What a column holds, with an answer for one that holds nothing.
    pub(crate) fn get_or<T: FromValue>(
        &mut self,
        column: &'static str,
        nothing: T,
    ) -> Result<T, StoreError> {
        Ok(self.get::<Option<T>>(column)?.unwrap_or(nothing))
    }

    /// Whether there is such a column at all.
    pub(crate) fn has(&self, column: &str) -> bool {
        self.0
            .columns_ref()
            .iter()
            .any(|known| known.name_str() == column)
    }

    /// Whether a switch is on. The schema has them as numbers and as the texts `0` and `1`.
    pub(crate) fn flag(&mut self, column: &'static str) -> Result<bool, StoreError> {
        Ok(match self.get::<Value>(column)? {
            Value::Bytes(text) => text == b"1",
            Value::Int(number) => number != 0,
            Value::UInt(number) => number != 0,
            _ => false,
        })
    }
}

/// A text for the end of a pattern, in which nothing means anything but itself.
pub(crate) fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}
