//! Whether the database has what it finds rows by quickly.
//!
//! The hotel works without, and slowly. So it is said. Only what [`OURS`] has is made, and nothing is taken away.

use std::collections::BTreeMap;
use std::time::Instant;

use mysql::Conn;
use mysql::prelude::Queryable;
use octane_persistence::{Database, DatabaseConfig};
use serde::Deserialize;

use super::UpgradeError;

/// What the hotel asks often enough to need one for, as the emulator has it.
const CONTRACT: &str = include_str!("../../../../database/emulator/indexes.json");

/// What the emulator's list does not have, and what each is for. Hotels that have run for years can be without: they then go
/// through the furniture of everybody whenever somebody comes in.
const OURS: [(&str, &str, &[&str]); 1] =
    [("items", "idx_items_user_room", &["user_id", "room_id"])];

/// For how many seconds a table may be in use by others before it is left as it is.
const WAITS_FOR: &str = "SET SESSION lock_wait_timeout = 30";

const INDEXES: &str = "SELECT TABLE_NAME, INDEX_NAME, NON_UNIQUE, COLUMN_NAME FROM information_schema.STATISTICS \
     WHERE TABLE_SCHEMA = DATABASE() ORDER BY TABLE_NAME, INDEX_NAME, SEQ_IN_INDEX";

#[derive(Deserialize)]
struct Contract {
    indexes: Vec<Wanted>,
}

#[derive(Deserialize)]
struct Wanted {
    name: String,
    table: String,
    columns: Vec<String>,
}

#[derive(Debug, Default)]
struct Index {
    is_unique: bool,
    columns: Vec<String>,
}

/// How the indexes of a database are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Indexes {
    /// How many there have to be.
    pub wanted: usize,
    /// Those that are not there, nor another that does as well.
    pub missing: Vec<String>,
    /// Those that do nothing another does not.
    pub idle: Vec<String>,
}

type Tables = BTreeMap<String, BTreeMap<String, Index>>;

/// Looks at them. Nothing is changed.
///
/// # Errors
///
/// [`UpgradeError`] when the database cannot be looked at.
pub fn look_at_indexes(access: &DatabaseConfig) -> Result<Indexes, UpgradeError> {
    let mut contract: Contract = serde_json::from_str(CONTRACT)
        .map_err(|error| UpgradeError::Contract(vec![error.to_string()]))?;
    contract.indexes.extend(ours());
    let mut conn = Database::migration_conn(access)?;
    Ok(compare(&contract, &tables(&mut conn)?))
}

fn ours() -> impl Iterator<Item = Wanted> {
    OURS.into_iter().map(|(table, name, columns)| Wanted {
        name: name.to_owned(),
        table: table.to_owned(),
        columns: columns.iter().map(|&it| it.to_owned()).collect(),
    })
}

/// Adds the indexes of the hotel's own list that are not there, nor another that does as well. Says which.
///
/// # Errors
///
/// [`UpgradeError`] when the database cannot be looked at, or does not take one. Those before it are there then.
pub fn add_indexes(access: &DatabaseConfig) -> Result<Vec<String>, UpgradeError> {
    let mut conn = Database::migration_conn(access)?;
    let tables = tables(&mut conn)?;
    let mut added = Vec::new();
    for wanted in ours() {
        // A table that is not there is somebody else's to say.
        let is_missing = tables.contains_key(&wanted.table) && !is_there(&wanted, &tables);
        if !is_missing {
            continue;
        }
        let Wanted {
            name,
            table,
            columns,
        } = wanted;
        tracing::info!(
            table,
            name,
            "an index is missing and is being added, which can take a while"
        );
        let begun = Instant::now();
        conn.query_drop(WAITS_FOR)?;
        let columns = columns.join("`, `");
        conn.query_drop(format!(
            "ALTER TABLE `{table}` ADD INDEX `{name}` (`{columns}`)"
        ))?;
        let took = begun.elapsed().as_millis();
        tracing::info!(table, name, took_ms = took, "the index is there");
        added.push(name);
    }
    Ok(added)
}

fn tables(conn: &mut Conn) -> Result<Tables, UpgradeError> {
    let rows: Vec<(String, String, i64, Option<String>)> = conn.query(INDEXES)?;
    let mut tables = Tables::new();
    for (table, name, is_common, column) in rows {
        let table = tables.entry(table.to_lowercase()).or_default();
        let index = table.entry(name.to_lowercase()).or_default();
        index.is_unique = is_common == 0;
        index.columns.extend(column.map(|it| it.to_lowercase()));
    }
    Ok(tables)
}

/// Whether it is there, or another that does as well.
fn is_there(wanted: &Wanted, tables: &Tables) -> bool {
    let table = tables.get(&wanted.table.to_lowercase());
    let mut indexes = table.into_iter().flat_map(BTreeMap::values);
    indexes.any(|index| index.columns.starts_with(&wanted.columns))
}

fn compare(contract: &Contract, tables: &Tables) -> Indexes {
    let missing = contract.indexes.iter().filter(|it| !is_there(it, tables));
    let missing = missing.map(|it| format!("{}.{}({})", it.table, it.name, it.columns.join(", ")));
    let mut missing: Vec<String> = missing.collect();
    missing.sort();

    let mut idle = Vec::new();
    let named = |name: &String| {
        let mut wanted = contract.indexes.iter();
        wanted.any(|it| it.table.eq_ignore_ascii_case(name))
    };
    for (table, indexes) in tables.iter().filter(|(name, _)| named(name)) {
        let common = || indexes.iter().filter(|(_, index)| !index.is_unique);
        for (name, index) in common() {
            let longer = common().filter(|(_, other)| {
                other.columns.len() > index.columns.len()
                    && other.columns.starts_with(&index.columns)
            });
            if let Some((other, _)) = longer.min_by_key(|(name, it)| (it.columns.len(), *name)) {
                idle.push(format!("{table}.{name} is covered by {other}"));
            }
        }
    }
    idle.sort();
    Indexes {
        wanted: contract.indexes.len(),
        missing,
        idle,
    }
}

/// Looks at them and says how they are.
pub fn audit_indexes(access: &DatabaseConfig) {
    let indexes = match look_at_indexes(access) {
        Ok(indexes) => indexes,
        Err(error) => {
            tracing::warn!(%error, "the indexes of the database could not be looked at");
            return;
        }
    };
    let (wanted, missing) = (indexes.wanted, &indexes.missing);
    if missing.is_empty() {
        tracing::info!(wanted, "the database has every index the hotel needs");
    } else {
        tracing::warn!(
            wanted,
            ?missing,
            "the database will be slow without some indexes"
        );
    }
    if !indexes.idle.is_empty() {
        let count = indexes.idle.len();
        tracing::debug!(count, idle = ?indexes.idle, "some indexes do nothing that others do not");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(is_unique: bool, columns: &[&str]) -> Index {
        Index {
            is_unique,
            columns: columns.iter().map(|&it| it.to_owned()).collect(),
        }
    }

    #[test]
    fn a_longer_index_does_what_a_shorter_one_would() {
        let wanted = |name: &str, columns: &[&str]| Wanted {
            name: name.to_owned(),
            table: "badges".to_owned(),
            columns: index(false, columns).columns,
        };
        let contract = Contract {
            indexes: vec![
                wanted("by_user", &["user"]),
                wanted("by_code", &["code", "user"]),
            ],
        };
        let table = |indexes: Vec<(&str, Index)>| {
            let indexes = indexes.into_iter().map(|(name, it)| (name.to_owned(), it));
            Tables::from([("badges".to_owned(), indexes.collect())])
        };
        let found = compare(
            &contract,
            &table(vec![
                ("primary", index(true, &["user"])),
                ("a", index(false, &["code"])),
                ("b", index(false, &["code", "slot"])),
                ("c", index(false, &["code", "place"])),
                ("d", index(false, &["code", "place", "slot"])),
            ]),
        );
        assert_eq!(found.missing, ["badges.by_code(code, user)"]);
        assert_eq!(
            found.idle,
            ["badges.a is covered by b", "badges.c is covered by d"]
        );
        assert_eq!(compare(&contract, &Tables::new()).missing.len(), 2);
    }
}
