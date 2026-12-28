//! Where in tables the numbers are that boxes about any variable go by.
//!
//! Such a box is about a number whatever has it, and only if its variable is a table does it have to say where in it that
//! is. Each writes it in a way of its own.

use serde::{Deserialize, Serialize};

use super::Address;
use crate::furniture::wired::variable::{Operand, Subject};

/// What an effect says that changes a number.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ChangeCells {
    destination_address: Address,
    reference_address: Address,
    reference_constant: String,
}

/// What a condition says that compares one with another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CompareCells {
    address: Address,
    reference_address: Address,
    reference_constant: String,
}

/// What one says that asks whether something has a variable: whether a table has to have a row in some place.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RowCell {
    existence_mode: i32,
    address: Address,
}

/// What an extra says that writes a number into messages.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OneCell {
    /// Where the number is.
    pub address: Address,
}

/// Where two numbers are that a box goes by, and the one it goes by if there is no second.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cells {
    /// The first.
    pub first: Address,
    /// The second.
    pub second: Address,
    /// The number, if that is one.
    pub number: Option<i64>,
}

impl Cells {
    /// Those of a variable that something is done or compared with, and of that.
    #[must_use]
    pub fn of(what: &Subject, with: &Operand) -> Self {
        Self {
            first: what.cell.clone().unwrap_or_default(),
            second: with.what.cell.clone().unwrap_or_default(),
            number: Some(with.in_table),
        }
    }
}

/// A number somebody has typed, or zero if there is nothing.
fn typed(number: &str) -> Option<i64> {
    let number = number.trim_matches(|character| character <= ' ');
    if number.is_empty() {
        Some(0)
    } else {
        number.parse().ok()
    }
}

impl From<ChangeCells> for Cells {
    fn from(from: ChangeCells) -> Self {
        Self {
            first: from.destination_address,
            second: from.reference_address,
            number: typed(&from.reference_constant),
        }
    }
}

impl From<CompareCells> for Cells {
    fn from(from: CompareCells) -> Self {
        Self {
            first: from.address,
            second: from.reference_address,
            number: typed(&from.reference_constant),
        }
    }
}

impl From<Cells> for ChangeCells {
    fn from(from: Cells) -> Self {
        Self {
            destination_address: from.first,
            reference_address: from.second,
            reference_constant: from.number.unwrap_or_default().to_string(),
        }
    }
}

impl From<Cells> for CompareCells {
    fn from(from: Cells) -> Self {
        Self {
            address: from.first,
            reference_address: from.second,
            reference_constant: from.number.unwrap_or_default().to_string(),
        }
    }
}

impl Default for ChangeCells {
    fn default() -> Self {
        Self::from(Cells::default())
    }
}

impl Default for CompareCells {
    fn default() -> Self {
        Self::from(Cells::default())
    }
}

impl RowCell {
    /// Whether there has to be a row, and in which place.
    #[must_use]
    pub fn parts(self) -> (bool, Address) {
        (self.existence_mode == 1, self.address)
    }

    /// The same as it is written.
    #[must_use]
    pub fn new(by_row: bool, address: Address) -> Self {
        Self {
            existence_mode: by_row.into(),
            address,
        }
    }
}
