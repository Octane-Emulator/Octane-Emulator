//! The migration runner against a real MariaDB.
//!
//! These need a server, and are skipped when `OCTANE_TEST_DB_HOST` is unset so a checkout without
//! one still passes `cargo test`. CI provides one: see the `database` job in
//! `.github/workflows/ci.yml`. A test that is skipped everywhere proves nothing, so if these ever
//! stop running in CI they should be treated as failing.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stderr
)]

use std::collections::HashMap;
use std::io::Write;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mysql::TxOpts;
use mysql::prelude::Queryable;
use octane_persistence::database::{Database, DatabaseConfig, Isolation, PoolSizes, Tls};
use octane_persistence::history::History;
use octane_persistence::plan::OutOfOrder;
use octane_persistence::{Lifetimes, MigrateError, Migration, Slowness, migrate};

/// Keeps the databases of two tests in the same run apart.
static NEXT: AtomicU32 = AtomicU32::new(0);

/// Where the test server is, or `None` when there is not one.
fn server() -> Option<DatabaseConfig> {
    let host = std::env::var("OCTANE_TEST_DB_HOST").ok()?;

    Some(DatabaseConfig {
        host,
        port: std::env::var("OCTANE_TEST_DB_PORT")
            .ok()
            .and_then(|port| port.parse().ok())
            .unwrap_or(3306),
        user: std::env::var("OCTANE_TEST_DB_USER").unwrap_or_else(|_| "root".to_owned()),
        password: std::env::var("OCTANE_TEST_DB_PASSWORD").unwrap_or_default(),
        database: String::new(),
        ..DatabaseConfig::default()
    })
}

/// A database of its own, dropped when the test ends.
struct Fixture {
    config: DatabaseConfig,
    server: DatabaseConfig,
    name: String,
}

impl Fixture {
    /// `None` when there is no server to test against.
    fn new() -> Option<Self> {
        let server = server()?;
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.subsec_nanos());
        let name = format!(
            "octane_it_{unique}_{}",
            NEXT.fetch_add(1, Ordering::Relaxed)
        );

        let mut admin = Database::migration_conn(&server).expect("the test server is reachable");
        admin
            .query_drop(format!("CREATE DATABASE `{name}`"))
            .expect("a database of our own");

        let config = DatabaseConfig {
            database: name.clone(),
            ..server.clone()
        };

        Some(Self {
            config,
            server,
            name,
        })
    }

    fn conn(&self) -> mysql::Conn {
        Database::migration_conn(&self.config).expect("a connection")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let Ok(mut admin) = Database::migration_conn(&self.server) else {
            eprintln!("could not reach the server to drop `{}`", self.name);
            return;
        };
        if let Err(error) = admin.query_drop(format!("DROP DATABASE IF EXISTS `{}`", self.name)) {
            eprintln!("could not drop `{}`: {error}", self.name);
        }
    }
}

/// Runs the given migrations against the fixture's database.
fn run(
    fixture: &Fixture,
    scripts: &HashMap<String, String>,
    out_of_order: OutOfOrder,
) -> Result<octane_persistence::Report, MigrateError> {
    let migrations: Vec<Migration> = scripts
        .iter()
        .map(|(name, sql)| Migration::new(name, sql).expect("a valid migration"))
        .collect();

    migrate(
        &fixture.config,
        &migrations,
        |migration| {
            scripts
                .get(&migration.file_name())
                .cloned()
                .ok_or_else(|| std::io::Error::other("no such script"))
        },
        out_of_order,
    )
}

fn scripts(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(name, sql)| ((*name).to_owned(), (*sql).to_owned()))
        .collect()
}

/// Skips the test when there is no server, unless something says there should be one.
///
/// A test that is skipped reports as passing, which is how a suite ends up proving nothing at all.
/// CI sets `OCTANE_TEST_DB_REQUIRED`, so a CI that loses its database fails here rather than going
/// quietly green.
macro_rules! fixture {
    () => {
        match Fixture::new() {
            Some(fixture) => fixture,
            None => {
                assert!(
                    std::env::var_os("OCTANE_TEST_DB_REQUIRED").is_none(),
                    "a database was required but OCTANE_TEST_DB_HOST is not set"
                );
                eprintln!("skipped: OCTANE_TEST_DB_HOST is not set");
                return;
            }
        }
    };
}

#[test]
fn an_empty_database_gets_every_migration_once() {
    let fixture = fixture!();
    let scripts = scripts(&[
        (
            "V20260518000000__first.sql",
            "CREATE TABLE first_step (id INT PRIMARY KEY);",
        ),
        (
            "V20260518000100__second.sql",
            "CREATE TABLE second_step (id INT PRIMARY KEY);",
        ),
    ]);

    let report = run(&fixture, &scripts, OutOfOrder::Refuse).expect("migrated");
    assert_eq!(report.applied.len(), 2, "both ran");
    assert!(report.changed_anything());

    let again = run(&fixture, &scripts, OutOfOrder::Refuse).expect("migrated");
    assert_eq!(again.applied.len(), 0, "a second run does nothing");
    assert!(!again.changed_anything());

    let mut conn = fixture.conn();
    let tables: Vec<String> = conn
        .query("SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE()")
        .expect("read the tables");
    assert!(tables.iter().any(|name| name == "first_step"), "{tables:?}");
    assert!(
        tables.iter().any(|name| name == "second_step"),
        "{tables:?}"
    );
}

/// A migration file is sent whole rather than split on semicolons, so a semicolon inside a string
/// literal is just a character. Splitting would cut this file in the middle of the `INSERT`.
#[test]
fn a_semicolon_inside_a_string_literal_is_not_a_statement_boundary() {
    let fixture = fixture!();
    let scripts = scripts(&[(
        "V20260518000000__quotes.sql",
        "CREATE TABLE quotes (id INT PRIMARY KEY, saying VARCHAR(100) NOT NULL);
         INSERT INTO quotes (id, saying) VALUES (1, 'one; two; three');",
    )]);

    run(&fixture, &scripts, OutOfOrder::Refuse).expect("migrated");

    let mut conn = fixture.conn();
    let saying: Option<String> = conn
        .query_first("SELECT saying FROM quotes WHERE id = 1")
        .expect("read the row");
    assert_eq!(saying.as_deref(), Some("one; two; three"));
}

/// The claim the history's design rests on: MariaDB commits DDL as it goes, so a migration that
/// fails part way through has already changed the database. This proves it rather than assuming it,
/// and proves the next startup refuses instead of running the rest on top.
#[test]
fn a_migration_that_fails_part_way_leaves_the_database_marked_and_blocks_the_next_run() {
    let fixture = fixture!();
    let scripts = scripts(&[(
        "V20260518000000__half.sql",
        "CREATE TABLE ran_before_the_failure (id INT PRIMARY KEY);
         THIS IS NOT SQL;",
    )]);

    let error = run(&fixture, &scripts, OutOfOrder::Refuse).expect_err("it must fail");
    assert!(matches!(error, MigrateError::Statement { .. }), "{error:?}");

    let mut conn = fixture.conn();
    let tables: Vec<String> = conn
        .query("SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE()")
        .expect("read the tables");
    assert!(
        tables.iter().any(|name| name == "ran_before_the_failure"),
        "the first statement was committed and cannot be undone: {tables:?}"
    );

    let unfinished = History::new(&mut conn)
        .unfinished()
        .expect("read the history");
    assert_eq!(unfinished.len(), 1, "{unfinished:?}");

    let again = run(&fixture, &scripts, OutOfOrder::Refuse).expect_err("it must refuse");
    assert!(
        matches!(again, MigrateError::Unfinished { .. }),
        "a second run must refuse rather than build on it: {again:?}"
    );
}

/// A hotel arriving from the reference implementation brings a Flyway history. Its versions are
/// taken as applied so they are not run again, with no fingerprint, because Flyway's cannot be
/// reproduced here.
#[test]
fn a_flyway_history_is_adopted_rather_than_rerun() {
    let fixture = fixture!();
    let mut conn = fixture.conn();
    conn.query_drop(
        "CREATE TABLE `flyway_schema_history` (
            `installed_rank` INT NOT NULL,
            `version` VARCHAR(50) NULL,
            `description` VARCHAR(200) NOT NULL,
            `success` TINYINT(1) NOT NULL,
            PRIMARY KEY (`installed_rank`)
        ) ENGINE=InnoDB",
    )
    .expect("a Flyway history");
    conn.query_drop(
        "INSERT INTO `flyway_schema_history` VALUES
            (1, '20260518000000', 'base database', 1),
            (2, '20260518000100', 'polaris tables', 1),
            (3, NULL, '<< Flyway Baseline >>', 1),
            (4, '20260518000200', 'a migration that failed', 0)",
    )
    .expect("rows");

    let scripts = scripts(&[
        (
            "V20260518000000__base_database.sql",
            "CREATE TABLE must_not_run (id INT);",
        ),
        (
            "V20260518000100__polaris_tables.sql",
            "CREATE TABLE must_not_run_either (id INT);",
        ),
        (
            "V20260601000000__new_work.sql",
            "CREATE TABLE new_work (id INT PRIMARY KEY);",
        ),
    ]);

    let report = run(&fixture, &scripts, OutOfOrder::Refuse).expect("migrated");

    assert_eq!(
        report.adopted, 2,
        "the baseline row and the failed one are not versions we take"
    );
    assert_eq!(report.applied.len(), 1, "only the new migration runs");

    let tables: Vec<String> = conn
        .query("SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE()")
        .expect("read the tables");
    assert!(
        !tables.iter().any(|name| name == "must_not_run"),
        "{tables:?}"
    );
    assert!(tables.iter().any(|name| name == "new_work"), "{tables:?}");

    let adopted: Vec<(u64, Option<u64>)> = conn
        .query("SELECT version, checksum FROM octane_schema_history ORDER BY version")
        .expect("read our history");
    assert_eq!(
        adopted.first().map(|(_, checksum)| *checksum),
        Some(None),
        "an adopted migration records no fingerprint"
    );
}

/// Editing a migration after it ran is caught on the next startup.
#[test]
fn a_migration_edited_after_it_ran_is_caught_on_the_next_startup() {
    let fixture = fixture!();
    let before = scripts(&[(
        "V20260518000000__a_table.sql",
        "CREATE TABLE a_table (id INT PRIMARY KEY);",
    )]);
    run(&fixture, &before, OutOfOrder::Refuse).expect("migrated");

    let after = scripts(&[(
        "V20260518000000__a_table.sql",
        "CREATE TABLE a_table (id BIGINT PRIMARY KEY);",
    )]);

    let error = run(&fixture, &after, OutOfOrder::Refuse).expect_err("it must refuse");

    assert!(
        matches!(
            error,
            MigrateError::Plan(octane_persistence::PlanError::Changed { .. })
        ),
        "{error:?}"
    );
}

/// The security property the game's pool rests on.
///
/// This driver asks for permission to send several statements per request on every connection it
/// makes, and gives no way to decline — an earlier version of this file asserted the pool refused
/// them, and a real server said otherwise. What does hold is that a statement sent with its values
/// apart from its text is prepared first, and a prepare accepts exactly one statement whatever the
/// connection is allowed to do. That is why the pool hands out a connection that can do nothing
/// else.
#[test]
fn a_statement_with_its_values_apart_cannot_carry_a_second_one() {
    let fixture = fixture!();
    let pool = Database::connect(&fixture.config).expect("a pool");
    let mut conn = pool.conn().expect("a connection");

    conn.exec_drop("SELECT 1", ())
        .expect("one statement is fine");

    let several = conn.exec_drop("SELECT 1; SELECT 2", ());

    assert!(
        several.is_err(),
        "a prepared statement carried two statements, so the pool's guarantee does not hold"
    );
}

/// And the thing that guarantee protects: a value that came from a player is never part of the text
/// the server parses, so a semicolon in it is just a character.
#[test]
fn a_value_that_looks_like_sql_stays_a_value() {
    let fixture = fixture!();
    let mut setup = fixture.conn();
    setup
        .query_drop("CREATE TABLE mottos (id INT PRIMARY KEY, motto VARCHAR(100) NOT NULL)")
        .expect("a table");

    let pool = Database::connect(&fixture.config).expect("a pool");
    let mut conn = pool.conn().expect("a connection");

    let hostile = "x'); DROP TABLE mottos; -- ";
    conn.exec_drop("INSERT INTO mottos (id, motto) VALUES (?, ?)", (1, hostile))
        .expect("the value is stored, not run");

    let stored: Option<String> = conn
        .exec_first("SELECT motto FROM mottos WHERE id = ?", (1,))
        .expect("read it back");
    assert_eq!(stored.as_deref(), Some(hostile));
}

fn text_of(log: &Log) -> String {
    String::from_utf8(log.0.lock().unwrap().clone()).unwrap()
}

/// The number the server has given to a connection.
fn number(conn: &mut octane_persistence::Prepared<octane_persistence::PooledConn>) -> u64 {
    let number: Option<u64> = conn.exec_first("SELECT CONNECTION_ID()", ()).unwrap();
    number.unwrap()
}

/// Waits until something is so, which takes a round of whoever looks after the pool.
fn until(is_so: impl Fn() -> bool) {
    let begun = std::time::Instant::now();
    while !is_so() {
        assert!(
            begun.elapsed() < Duration::from_secs(10),
            "it never came to that"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn connections_that_are_not_needed_are_closed_down_to_as_many_as_are_kept() {
    let fixture = fixture!();
    let pool = Database::connect(&DatabaseConfig {
        pool: PoolSizes {
            idle: 1,
            maximum: 4,
        },
        lifetimes: Lifetimes {
            idle: Some(Duration::from_millis(100)),
            oldest: None,
            lent: None,
        },
        ..fixture.config.clone()
    })
    .unwrap();
    assert_eq!((pool.in_use().open, pool.in_use().active), (1, 0));
    let lent: Vec<_> = (0..4).map(|_| pool.conn().unwrap()).collect();
    assert_eq!((pool.in_use().open, pool.in_use().active), (4, 4));
    drop(lent);
    assert_eq!((pool.in_use().open, pool.in_use().active), (4, 0));
    until(|| pool.in_use().open == 1);
    // The one that is left is kept, and works.
    let kept = number(&mut pool.conn().unwrap());
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(number(&mut pool.conn().unwrap()), kept);
}

#[test]
fn an_old_connection_makes_way_for_another_and_never_while_somebody_has_it() {
    let fixture = fixture!();
    let pool = Database::connect(&DatabaseConfig {
        pool: PoolSizes {
            idle: 1,
            maximum: 1,
        },
        lifetimes: Lifetimes {
            idle: None,
            oldest: Some(Duration::from_millis(200)),
            lent: None,
        },
        ..fixture.config.clone()
    })
    .unwrap();
    let mut conn = pool.conn().unwrap();
    let first = number(&mut conn);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(number(&mut conn), first);
    drop(conn);
    assert_ne!(number(&mut pool.conn().unwrap()), first);
    until(|| pool.in_use().open == 1);
}

#[test]
fn nobody_waits_for_a_connection_for_longer_than_is_said() {
    let fixture = fixture!();
    let pool = Database::connect(&DatabaseConfig {
        pool: PoolSizes {
            idle: 0,
            maximum: 1,
        },
        waits: Duration::from_millis(200),
        ..fixture.config.clone()
    })
    .unwrap();
    let held = pool.conn().unwrap();
    assert!(pool.conn().is_err());
    let waiting = std::thread::spawn({
        let pool = pool.clone();
        move || pool.conn().is_ok()
    });
    until(|| pool.in_use().waiting == 1);
    drop(held);
    assert!(waiting.join().unwrap());
    assert_eq!((pool.in_use().active, pool.in_use().waiting), (0, 0));
}

#[test]
fn a_connection_the_server_has_closed_is_made_again() {
    let fixture = fixture!();
    let pool = Database::connect(&DatabaseConfig {
        pool: PoolSizes {
            idle: 1,
            maximum: 1,
        },
        ..fixture.config.clone()
    })
    .unwrap();
    let first = number(&mut pool.conn().unwrap());
    fixture.conn().query_drop(format!("KILL {first}")).unwrap();
    assert_ne!(number(&mut pool.conn().unwrap()), first);
    assert_eq!(pool.in_use().open, 1);
}

#[test]
fn whoever_keeps_a_connection_for_long_is_reported_once() {
    let fixture = fixture!();
    let said = Log::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer({
            let said = said.clone();
            move || said.clone()
        })
        .with_ansi(false)
        .finish();
    // It is said on a thread of the pool's own.
    tracing::subscriber::set_global_default(subscriber).unwrap();
    let pool = Database::connect(&DatabaseConfig {
        pool: PoolSizes {
            idle: 0,
            maximum: 1,
        },
        lifetimes: Lifetimes {
            idle: None,
            oldest: None,
            lent: Some(Duration::from_millis(50)),
        },
        ..fixture.config.clone()
    })
    .unwrap();
    let conn = pool.conn().unwrap();
    until(|| text_of(&said).contains("has kept a connection"));
    std::thread::sleep(Duration::from_millis(200));
    drop(conn);
    let text = text_of(&said);
    assert_eq!(text.matches("has kept a connection").count(), 1, "{text}");
    assert!(text.contains("tests/database.rs:"), "{text}");
}

/// Migrations send whole files, which is the one place that permission is used.
#[test]
fn the_migration_connection_takes_a_whole_file() {
    let fixture = fixture!();
    let mut conn = fixture.conn();

    conn.query_drop("SELECT 1; SELECT 2")
        .expect("a migration connection takes a whole file");
}

/// Whether what goes over a connection is encrypted, as the server says.
fn is_encrypted(config: &DatabaseConfig) -> Result<bool, octane_persistence::DatabaseError> {
    let database = Database::connect(config)?;
    let (_, cipher): (String, String) = database
        .conn()?
        .exec_first("SHOW STATUS LIKE 'Ssl_cipher'", ())?
        .unwrap();
    Ok(!cipher.is_empty())
}

#[test]
fn a_connection_can_be_encrypted_and_a_stranger_is_not_believed() {
    let Some(server) = server() else { return };
    let with = |tls| DatabaseConfig {
        tls,
        pool: PoolSizes {
            idle: 0,
            maximum: 1,
        },
        ..server.clone()
    };
    assert!(!is_encrypted(&with(Tls::Off)).unwrap());
    match is_encrypted(&with(Tls::Trust)) {
        Ok(is_encrypted) => assert!(is_encrypted),
        // Some servers of tests have nothing to encrypt with, which is said in one of two ways.
        Err(error) => {
            let why = error.to_string();
            let has_nothing = why.contains("tls") || why.contains("secure connection");
            assert!(has_nothing, "{why}");
        }
    }
    // It made its certificate itself.
    is_encrypted(&with(Tls::KnownIssuer)).unwrap_err();
    is_encrypted(&with(Tls::KnownHost)).unwrap_err();
}

#[test]
fn a_row_can_be_read_and_then_be_locked_though_somebody_has_changed_it() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture
        .conn()
        .query_drop(
            "CREATE TABLE purse (id INT PRIMARY KEY, coins INT); INSERT INTO purse VALUES (1, 5)",
        )
        .unwrap();
    let seen = |isolation| {
        let config = DatabaseConfig {
            isolation,
            ..fixture.config.clone()
        };
        let database = Database::connect(&config).unwrap();
        let mut one = database.conn().unwrap();
        let mut one = one.transaction(TxOpts::default()).unwrap();
        let coins = "SELECT coins FROM purse WHERE id = 1";
        one.exec_first::<i32, _, _>(coins, ()).unwrap();
        let mut other = database.conn().unwrap();
        other
            .exec_drop("UPDATE purse SET coins = coins + 1", ())
            .unwrap();
        one.exec_first::<i32, _, _>(format!("{coins} FOR UPDATE"), ())
    };
    assert_eq!(seen(Isolation::Committed).unwrap(), Some(6));
    // With this one a server may refuse it, as newer ones do; others say what there is.
    if let Ok(coins) = seen(Isolation::Repeatable) {
        assert_eq!(coins, Some(7));
    }
}

#[test]
fn nobody_waits_for_ever_for_a_connection() {
    let Some(server) = server() else { return };
    let database = Database::connect(&DatabaseConfig {
        pool: PoolSizes {
            idle: 0,
            maximum: 1,
        },
        waits: Duration::from_millis(50),
        ..server
    })
    .unwrap();
    let taken = database.conn().unwrap();
    database.conn().unwrap_err();
    drop(taken);
    database.conn().unwrap();
}

/// Everything that is written to the log.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Write for Log {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn what_the_database_takes_long_over_is_reported_without_anybodys_values() {
    let Some(fixture) = Fixture::new() else {
        return;
    };
    fixture
        .conn()
        .query_drop("CREATE TABLE naps (length INT)")
        .unwrap();
    let log = Log::default();
    let to = log.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || to.clone())
        .finish();
    let slowness = Slowness {
        from: Duration::from_millis(100),
        ..Slowness::default()
    };
    tracing::subscriber::with_default(subscriber, || {
        for slowness in [Some(slowness), None] {
            let config = DatabaseConfig {
                slowness,
                ..fixture.config.clone()
            };
            let database = Database::connect(&config).unwrap();
            let mut conn = database.conn().unwrap();
            conn.exec_drop("SELECT 'quick'", ()).unwrap();
            conn.exec_drop("SELECT  SLEEP(0.15), 'secret'", ()).unwrap();
            let mut all = conn.transaction(TxOpts::default()).unwrap();
            all.exec_batch("INSERT INTO naps VALUES (SLEEP(?))", [(0.06,), (0.06,)])
                .unwrap();
        }
    });
    let told = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    let told: Vec<&str> = told.lines().collect();
    let [one, batch] = told[..] else {
        panic!("not these two: {told:?}");
    };
    assert!(one.contains("database.slow_query"), "{one}");
    assert!(one.contains("SELECT SLEEP(?), ?"), "{one}");
    let what = "BATCH size=? first=INSERT INTO naps VALUES (SLEEP(?))";
    assert!(batch.contains(what), "{batch}");
}
