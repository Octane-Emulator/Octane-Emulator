//! What a database has in it, and whether it is that of a hotel.

use std::collections::{BTreeMap, BTreeSet};

use mysql::prelude::Queryable;
use serde::Deserialize;

use super::UpgradeError;
use super::history::TABLE;
use super::old_ranks::{OLD, RANKS};

/// What the hotel needs of it, as the emulator has it after all of its migrations.
const CONTRACT: &str = include_str!("../../../../database/emulator/contract.json");

/// What the database of any hotel of this family has, old or new.
const SIGNATURE: [(&str, &[&str]); 7] = [
    ("users", &["id", "username", "password", "auth_ticket"]),
    ("rooms", &["id", "owner_id", "model"]),
    ("items", &["id", "user_id", "room_id", "item_id"]),
    ("items_base", &["id", "interaction_type"]),
    ("catalog_pages", &["id", "page_layout"]),
    ("emulator_settings", &["key", "value"]),
    ("users_currency", &["user_id", "type", "amount"]),
];

/// How somebody is let back in who has forgotten their password, where it matters what the columns are like.
const RESETS: &str = "password_resets";
const NUMBERS: &[&str] = &["tinyint", "smallint", "mediumint", "int", "bigint"];

/// What sort of database it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum State {
    /// There is nothing in it.
    Empty,
    /// It has a history.
    Managed,
    /// It is that of a hotel, and has none.
    Known,
    /// It is something else, that lacks these.
    Unknown(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Column {
    kind: String,
    length: Option<u64>,
    may_be_null: bool,
}

/// The tables in it, their columns and what is unique in them, all in small letters.
#[derive(Debug, Clone, Default)]
pub(super) struct Schema {
    tables: BTreeMap<String, BTreeMap<String, Column>>,
    unique: BTreeMap<String, BTreeSet<Vec<String>>>,
}

#[derive(Deserialize)]
struct Contract {
    tables: BTreeMap<String, Vec<String>>,
}

impl Schema {
    pub(super) fn read(conn: &mut impl Queryable) -> Result<Self, UpgradeError> {
        let mut schema = Self::default();
        let columns: Vec<(String, String, String, Option<u64>, String)> = conn.query(
            "SELECT TABLE_NAME, COLUMN_NAME, DATA_TYPE, CHARACTER_MAXIMUM_LENGTH, IS_NULLABLE \
             FROM information_schema.COLUMNS WHERE TABLE_SCHEMA = DATABASE()",
        )?;
        for (table, name, kind, length, may_be_null) in columns {
            let column = Column {
                kind: kind.to_lowercase(),
                length,
                may_be_null: may_be_null.eq_ignore_ascii_case("yes"),
            };
            let table = schema.tables.entry(table.to_lowercase()).or_default();
            table.insert(name.to_lowercase(), column);
        }
        let keys: Vec<(String, String, Option<String>)> = conn.query(
            "SELECT TABLE_NAME, INDEX_NAME, COLUMN_NAME FROM information_schema.STATISTICS \
             WHERE TABLE_SCHEMA = DATABASE() AND NON_UNIQUE = 0 ORDER BY TABLE_NAME, INDEX_NAME, SEQ_IN_INDEX",
        )?;
        let mut unique: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
        for (table, key, column) in keys {
            if let Some(column) = column {
                let key = unique.entry((table.to_lowercase(), key)).or_default();
                key.push(column.to_lowercase());
            }
        }
        for ((table, _), columns) in unique {
            schema.unique.entry(table).or_default().insert(columns);
        }
        Ok(schema)
    }

    pub(super) fn has_table(&self, table: &str) -> bool {
        self.tables.contains_key(table)
    }

    pub(super) fn has_column(&self, table: &str, column: &str) -> bool {
        self.column(table, column).is_some()
    }

    fn column(&self, table: &str, column: &str) -> Option<&Column> {
        self.tables.get(table)?.get(column)
    }

    /// Says what sort of database this is. A history with nothing in it says as much as none.
    pub(super) fn state(&self, conn: &mut impl Queryable) -> Result<State, UpgradeError> {
        if self.has_table(TABLE) {
            let lines: Option<u64> = conn.query_first(format!("SELECT COUNT(*) FROM `{TABLE}`"))?;
            if lines.unwrap_or(0) > 0 {
                return Ok(State::Managed);
            }
        }
        let tables: Option<u64> = conn.query_first(format!(
            "SELECT COUNT(*) FROM information_schema.TABLES \
             WHERE TABLE_SCHEMA = DATABASE() AND TABLE_TYPE = 'BASE TABLE' AND TABLE_NAME <> '{TABLE}'"
        ))?;
        if tables.unwrap_or(0) == 0 {
            return Ok(State::Empty);
        }
        let missing = self.missing_of_a_hotel();
        Ok(if missing.is_empty() {
            State::Known
        } else {
            State::Unknown(missing)
        })
    }

    fn missing_of_a_hotel(&self) -> Vec<String> {
        let mut missing = Vec::new();
        for (table, columns) in SIGNATURE {
            if !self.has_table(table) {
                missing.push(table.to_owned());
                continue;
            }
            let lacks = columns.iter().filter(|it| !self.has_column(table, it));
            missing.extend(lacks.map(|column| format!("{table}.{column}")));
        }
        // Its ranks are in either of these.
        if ![OLD, RANKS]
            .iter()
            .any(|it| self.has_column(it, "rank_name"))
        {
            missing.push(RANKS.to_owned());
        }
        missing
    }

    /// What it lacks of all that the hotel needs. Whatever else is in it does no harm.
    pub(super) fn faults(&self) -> Result<Vec<String>, UpgradeError> {
        let contract: Contract = serde_json::from_str(CONTRACT)
            .map_err(|error| UpgradeError::Contract(vec![error.to_string()]))?;
        let mut faults = Vec::new();
        for (table, columns) in contract.tables {
            let table = table.to_lowercase();
            // The emulator has it still, and nothing here goes by it.
            if table == OLD {
                continue;
            }
            if !self.has_table(&table) {
                faults.push(format!("missing table {table}"));
                continue;
            }
            for column in columns {
                let column = column.to_lowercase();
                if !self.has_column(&table, &column) {
                    faults.push(format!("missing column {table}.{column}"));
                }
            }
        }
        self.faults_of_resets(&mut faults);
        Ok(faults)
    }

    fn faults_of_resets(&self, faults: &mut Vec<String>) {
        if !self.has_table(RESETS) {
            return;
        }
        let some: [(&str, &[&str], Option<u64>, bool); 4] = [
            ("user_id", NUMBERS, None, true),
            ("token", &["varchar"], Some(64), false),
            ("expires_at", &["timestamp", "datetime"], None, false),
            ("created_ip", &["varchar"], Some(45), false),
        ];
        for (name, kinds, least, may_be_null) in some {
            let Some(column) = self.column(RESETS, name) else {
                continue;
            };
            if !kinds.contains(&column.kind.as_str()) {
                let kinds = kinds.join(", ");
                faults.push(format!(
                    "{RESETS}.{name} is {} and not one of {kinds}",
                    column.kind
                ));
            }
            if least.is_some() && column.length < least {
                faults.push(format!("{RESETS}.{name} is too short"));
            }
            if column.may_be_null && !may_be_null {
                faults.push(format!("{RESETS}.{name} may be null"));
            }
        }
        for key in ["user_id", "token"] {
            let unique = self.unique.get(RESETS);
            if !unique.is_some_and(|keys| keys.contains(&vec![key.to_owned()])) {
                faults.push(format!("missing unique key {RESETS}({key})"));
            }
        }
    }
}
