//! A hotel's database, for one test.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use mysql::prelude::Queryable;
use polaris_persistence::{Database, DatabaseConfig};
use polaris_server::store::MySqlStore;

const SCHEMA: &str = include_str!("schema.sql");

/// Keeps the databases of two tests in the same run apart.
static NEXT: AtomicU32 = AtomicU32::new(0);

/// A database that is dropped when the test ends.
pub(crate) struct Fixture {
    server: DatabaseConfig,
    pub(crate) name: String,
    pub(crate) store: MySqlStore,
}

impl Fixture {
    /// One with the emulator's tables, and nothing in them.
    pub(crate) fn new() -> Option<Self> {
        let fixture = Self::empty()?;
        fixture.run(SCHEMA);
        Some(fixture)
    }

    /// One without tables. `None` when there is no server to test against, which CI does not accept.
    pub(crate) fn empty() -> Option<Self> {
        let var = |name| std::env::var(name).ok();
        let Some(host) = var("POLARIS_TEST_DB_HOST") else {
            assert!(
                var("POLARIS_TEST_DB_REQUIRED").is_none(),
                "a database is required, and POLARIS_TEST_DB_HOST names none"
            );
            return None;
        };
        let server = DatabaseConfig {
            host,
            port: var("POLARIS_TEST_DB_PORT")
                .and_then(|port| port.parse().ok())
                .unwrap_or(3306),
            user: var("POLARIS_TEST_DB_USER").unwrap_or_else(|| "root".to_owned()),
            password: var("POLARIS_TEST_DB_PASSWORD").unwrap_or_default(),
            ..DatabaseConfig::default()
        };

        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("polaris_it_hotel_{unique}_{number}");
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
        })
    }

    /// Runs statements, separated by semicolons at the end of a line.
    pub(crate) fn run(&self, sql: &str) {
        let mut conn = self.conn();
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

    /// The first column of the first row, as text.
    pub(crate) fn ask(&self, question: &str) -> String {
        self.conn()
            .query_first::<String, _>(question)
            .unwrap()
            .expect("a row")
    }

    fn conn(&self) -> mysql::Conn {
        Database::migration_conn(&DatabaseConfig {
            database: self.name.clone(),
            ..self.server.clone()
        })
        .expect("a connection")
    }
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
