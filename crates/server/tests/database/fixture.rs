//! A hotel's database, for one test.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use mysql::prelude::Queryable;
use octane_persistence::{Database, DatabaseConfig, Isolation};
use octane_server::store::MySqlStore;

/// The tables as the emulator's migrations leave them.
pub(crate) const SCHEMA: &str = include_str!("schema.sql");

/// Those of a hotel that has been running for years, which has to keep working too. What it has more
/// than the others is not looked at.
pub(crate) const OLD_SCHEMA: &str = include_str!("../../../../Old_setup/export.sql");

/// Those of [`SCHEMA`] that the old hotel has not had yet. The server does without them.
const NOT_THERE_YET: [&str; 4] = [
    "campaign_schedule",
    "users_pending_rewards",
    "users_reserved_names",
    "wired_chest_notifications",
];

/// How the tables compare texts in the tests, each in another way. A hotel that has been running for years has tables with
/// this and with that, and MariaDB takes no question in which two of those meet unless it says what goes.
/// These put plain letters in the order everybody does; others have `ch` come after `co`.
const COLLATIONS: [&str; 14] = [
    "general",
    "unicode",
    "unicode_520",
    "icelandic",
    "romanian",
    "slovenian",
    "polish",
    "estonian",
    "spanish",
    "swedish",
    "persian",
    "sinhala",
    "german2",
    "myanmar",
];

/// Keeps the databases of two tests in the same run apart.
static NEXT: AtomicU32 = AtomicU32::new(0);

/// A database that is dropped when the test ends.
pub(crate) struct Fixture {
    server: DatabaseConfig,
    pub(crate) name: String,
    pub(crate) store: MySqlStore,
    /// Kept open: a recording that is played over runs and asks tens of thousands of things.
    running: Kept,
    asking: Kept,
}

/// A connection, once there has been a need for it.
type Kept = Mutex<Option<mysql::Conn>>;

impl Fixture {
    /// Whether the tests go over the tables of a hotel that has been running for years.
    pub(crate) fn is_old() -> bool {
        std::env::var("OCTANE_TEST_DB_SCHEMA").is_ok_and(|schema| schema == "old")
    }

    /// One with the emulator's tables, and nothing in them.
    pub(crate) fn new() -> Option<Self> {
        let fixture = Self::empty()?;
        if Self::is_old() {
            fixture.run(&old_schema());
        } else {
            fixture.run(&mixed_schema());
        }
        Some(fixture)
    }

    /// The same, but its tables compare texts as they do in a new hotel.
    pub(crate) fn plain() -> Option<Self> {
        if Self::is_old() {
            return Self::new();
        }
        let fixture = Self::empty()?;
        fixture.run(SCHEMA);
        Some(fixture)
    }

    /// One without tables. `None` when there is no server to test against, which CI does not accept.
    pub(crate) fn empty() -> Option<Self> {
        let var = |name| std::env::var(name).ok();
        let Some(host) = var("OCTANE_TEST_DB_HOST") else {
            assert!(
                var("OCTANE_TEST_DB_REQUIRED").is_none(),
                "a database is required, and OCTANE_TEST_DB_HOST names none"
            );
            return None;
        };
        let server = DatabaseConfig {
            host,
            port: var("OCTANE_TEST_DB_PORT")
                .and_then(|port| port.parse().ok())
                .unwrap_or(3306),
            user: var("OCTANE_TEST_DB_USER").unwrap_or_else(|| "root".to_owned()),
            password: var("OCTANE_TEST_DB_PASSWORD").unwrap_or_default(),
            ..DatabaseConfig::default()
        };

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("octane_it_hotel_{unique}_{number}");
        let mut admin = Database::migration_conn(&server).expect("the test server is reachable");
        admin
            .query_drop(format!(
                "CREATE DATABASE `{name}` CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
            ))
            .expect("a database of our own");

        let config = DatabaseConfig {
            database: name.clone(),
            ..server.clone()
        };
        let database = Database::connect(&config).expect("our database");
        Some(Self {
            server,
            name,
            store: MySqlStore::new(database),
            running: Kept::default(),
            asking: Kept::default(),
        })
    }

    /// Where it is.
    pub(crate) fn access(&self) -> DatabaseConfig {
        DatabaseConfig {
            database: self.name.clone(),
            ..self.server.clone()
        }
    }

    /// Another way to the same database, for a hotel of its own.
    pub(crate) fn another_store(&self) -> MySqlStore {
        self.store_that_sees(Isolation::default())
    }

    /// The same for a hotel whose transactions see this much of others.
    pub(crate) fn store_that_sees(&self, isolation: Isolation) -> MySqlStore {
        let config = DatabaseConfig {
            isolation,
            ..self.access()
        };
        MySqlStore::new(Database::connect(&config).expect("our database"))
    }

    /// Runs statements, separated by semicolons at the end of a line.
    ///
    /// These may name people and rooms there are not, which an old hotel would not take. It is only the
    /// server that is held to that.
    pub(crate) fn run(&self, sql: &str) {
        let mut conn = self.conn(&self.running);
        let conn = conn.as_mut().unwrap();
        conn.query_drop(
            "SET FOREIGN_KEY_CHECKS = 0, SQL_MODE = CONCAT(@@SQL_MODE, ',NO_AUTO_VALUE_ON_ZERO')",
        )
        .unwrap();
        let sql: String = sql
            .lines()
            .filter(|line| !line.starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        for statement in sql.split(";\n").map(str::trim).filter(|s| !s.is_empty()) {
            conn.query_drop(statement)
                .unwrap_or_else(|error| panic!("{error}\nin {statement}"));
        }
    }

    /// Whether this structure of the database has this column of this table.
    pub(crate) fn has_column(&self, table: &str, column: &str) -> bool {
        let count = self.ask(&format!(
            "SELECT COUNT(*) FROM information_schema.columns WHERE table_schema = DATABASE() \
                 AND table_name = '{table}' AND column_name = '{column}'"
        ));
        count == "1"
    }

    /// The first column of the first row, as text.
    pub(crate) fn ask(&self, question: &str) -> String {
        let mut conn = self.conn(&self.asking);
        let conn = conn.as_mut().unwrap();
        conn.query_first::<String, _>(question)
            .unwrap()
            .expect("a row")
    }

    /// The same, however long it is.
    pub(crate) fn ask_long(&self, question: &str) -> String {
        let mut conn = self.conn(&self.asking);
        let conn = conn.as_mut().unwrap();
        conn.query_drop("SET SESSION group_concat_max_len = 1000000")
            .unwrap();
        conn.query_first::<String, _>(question)
            .unwrap()
            .expect("a row")
    }

    /// Everything an answer has, as text. What is nothing is a `~`.
    pub(crate) fn rows(&self, question: &str) -> Vec<Vec<String>> {
        let mut conn = self.conn(&self.asking);
        let conn = conn.as_mut().unwrap();
        let rows: Vec<mysql::Row> = conn.query(question).unwrap();
        let text = |value| match value {
            mysql::Value::NULL => "~".to_owned(),
            value => mysql::from_value(value),
        };
        let row = |row: mysql::Row| row.unwrap().into_iter().map(text).collect();
        rows.into_iter().map(row).collect()
    }

    fn conn<'k>(&self, kept: &'k Kept) -> MutexGuard<'k, Option<mysql::Conn>> {
        let mut kept = kept.lock().unwrap();
        kept.get_or_insert_with(|| Database::migration_conn(&self.access()).expect("a connection"));
        kept
    }
}

/// The tables of [`SCHEMA`], no two in a row of which compare texts alike.
fn mixed_schema() -> String {
    let mut collations = COLLATIONS.iter().cycle();
    let mut schema = String::with_capacity(SCHEMA.len());
    for line in SCHEMA.lines() {
        let ends = line.starts_with(") ENGINE") && !line.contains("_bin");
        match line.split_once("COLLATE=utf8mb4_").filter(|_| ends) {
            Some((before, after)) => {
                let after =
                    after.trim_start_matches(|sign: char| sign.is_alphanumeric() || sign == '_');
                let collation = collations.next().unwrap();
                schema.extend([before, "COLLATE=utf8mb4_", collation, "_ci", after]);
            }
            None => schema.push_str(line),
        }
        schema.push('\n');
    }
    schema
}

/// The tables of [`SCHEMA`], as [`OLD_SCHEMA`] has them.
fn old_schema() -> String {
    let old = OLD_SCHEMA.replace('\r', "");
    let tables = SCHEMA.lines().filter_map(|line| {
        let name = line.strip_prefix("CREATE TABLE `")?;
        name.split('`').next()
    });
    let mut schema = String::new();
    for table in tables.filter(|table| !NOT_THERE_YET.contains(table)) {
        let start = format!("CREATE TABLE IF NOT EXISTS `{table}` (");
        let from = old
            .find(&start)
            .unwrap_or_else(|| panic!("the old hotel has no {table}"));
        let table = old.get(from..).and_then(|rest| rest.split(";\n").next());
        schema.push_str(table.expect("the whole table"));
        schema.push_str(";\n");
    }
    schema
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let dropped = Database::migration_conn(&self.server)
            .map_err(|error| error.to_string())
            .and_then(|mut admin| {
                admin
                    .query_drop(format!("DROP DATABASE IF EXISTS `{}`", self.name))
                    .map_err(|error| error.to_string())
            });
        if let Err(error) = dropped {
            eprintln!("could not drop `{}`: {error}", self.name);
        }
    }
}
