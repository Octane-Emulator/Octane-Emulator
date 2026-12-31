//! Bringing the database up to date, before anything of the hotel is read.
//!
//! The emulator's own migrations are in the program, and are run as the emulator runs them. A new database gets
//! all of them, one with a history those that are not in it, and that of a hotel without a history those of which
//! nothing can be seen in it. A database that is no hotel's is left alone. After that it has to have everything the hotel
//! needs.
//!
//! The history is the one the emulator goes by, so either of the two can open the hotel after the other, until
//! the old table of ranks has been taken away ([`drop_old_ranks`]).
//!
//! The database cannot undo what a migration does to a table. That is why it is copied first, and why a hotel does
//! not open after one that failed.

mod audit;
mod backup;
mod coded;
mod evidence;
mod history;
mod indexes;
mod old_ranks;
mod schema;
mod scripts;

use std::fmt::Write as _;
use std::time::Instant;

use mysql::Conn;
use mysql::prelude::Queryable;
use octane_persistence::{Database, DatabaseConfig, DatabaseError, Version};

pub use self::audit::{Audit, REPORT, Report, Strictness, audit, look_through};
pub use self::backup::{Backup, BackupError};
use self::evidence::Findings;
use self::history::History;
pub use self::indexes::{Indexes, add_indexes, audit_indexes, look_at_indexes};
pub use self::old_ranks::{OldRanks, drop_old_ranks};
use self::schema::{Schema, State};
use self::scripts::{Script, Work};

/// What nobody else may do at the same time.
const LOCK: &str = "octane_upgrade";
/// How many seconds somebody else is waited for.
const PATIENCE: u32 = 10;

/// How much of a statement is said when it fails.
const SHOWN: usize = 200;

/// Why a database is not up to date.
#[derive(Debug, thiserror::Error)]
pub enum UpgradeError {
    /// It cannot be reached.
    #[error(transparent)]
    Database(#[from] DatabaseError),
    /// It refused something that is asked before a migration is run.
    #[error("the database cannot be looked at: {0}")]
    Driver(#[from] mysql::Error),
    /// Somebody else is at it.
    #[error("another program is bringing the database up to date")]
    Busy,
    /// It is that of something else.
    #[error("the database has something in it, but is not that of a hotel, and nothing was changed: it lacks {}", .0.join(", "))]
    Unknown(Vec<String>),
    /// A migration failed before, and nobody has looked at it.
    #[error("migration {0} has failed before and did only part of what it does")]
    Unfinished(String),
    /// The history has one that is not in this program.
    #[error("the database has migration {0}, which this version of the hotel does not know")]
    Missing(String),
    /// One is not any more what was run.
    #[error("migration {0} is not what it was when it was run on this database")]
    Changed(String),
    /// A statement failed.
    #[error(
        "migration {version} failed at its statement {number}, and what came before that is done: {error}. It says: {statement}"
    )]
    Statement {
        /// Which migration.
        version: Version,
        /// Which of its statements, counted from one.
        number: usize,
        /// How that begins.
        statement: String,
        /// What the database says.
        error: mysql::Error,
    },
    /// One that is no statements could not go on.
    #[error("it cannot be gone on with: {0}")]
    Refused(String),
    /// The same, with which one that is.
    #[error("migration {version} failed: {error}")]
    Coded {
        /// Which migration.
        version: Version,
        /// Why.
        error: Box<Self>,
    },
    /// Something the hotel needs is not there.
    #[error("the database lacks what the hotel needs: {}", .0.join("; "))]
    Contract(Vec<String>),
    /// What is in it does not go together, and that is not put up with.
    #[error(
        "not all that is in the database goes together: {findings} things were found in {rows} rows, and {errors} could not be looked at"
    )]
    Untidy {
        /// How many things were found.
        findings: usize,
        /// How many could not be looked at.
        errors: usize,
        /// How many rows are wrong.
        rows: u64,
    },
    /// It could not be copied.
    #[error(transparent)]
    Backup(#[from] BackupError),
}

impl UpgradeError {
    /// What to do about it.
    #[must_use]
    pub fn advice(&self) -> &'static str {
        match self {
            Self::Database(_) | Self::Driver(_) => {
                "Is the database running, and may its user do everything in it?"
            }
            Self::Busy => "Is a hotel being opened in another window?",
            Self::Unknown(_) => {
                "Is db.database the right one? A new hotel needs one with nothing in it."
            }
            Self::Statement { error, .. } if is_there_already(error) => {
                "What it makes is there already, so the database is ahead of its history. --migrations=validate says \
                 which are, and --migrations=reconcile writes down that those have been run."
            }
            Self::Unfinished(_)
            | Self::Statement { .. }
            | Self::Coded { .. }
            | Self::Refused(_) => {
                "Put the copy back that was made before, or set right what is wrong. After that, --migrations=repair \
                 has it tried again."
            }
            Self::Missing(_) => {
                "The hotel was opened with a newer version, or with a newer Java emulator. Use that, or have this one leave \
                 the database as it is with db.migrate.on_startup=false in config.ini."
            }
            Self::Changed(_) => {
                "If the database is as it should be, --migrations=repair writes down what it is now."
            }
            Self::Contract(_) => {
                "Something was changed by hand. Put it back from a copy, or have it left as it is with \
                 db.migrate.on_startup=false in config.ini."
            }
            Self::Untidy { .. } => {
                "logging/database-integrity-audit.json, beside config.ini, has all of it. db.integrity.audit.mode=warn in \
                 config.ini, or --integrity=warn, has the hotel open all the same."
            }
            Self::Backup(_) => {
                "Install the client tools of MariaDB, or say where mariadb-dump is with db.migrations.backup.executable in \
                 config.ini. Whoever has made a copy already can set db.migrations.backup.enabled=0."
            }
        }
    }
}

/// Whether a statement failed because a table, column or key is there that it makes.
fn is_there_already(error: &mysql::Error) -> bool {
    matches!(error, mysql::Error::MySqlError(error) if matches!(error.code, 1050 | 1060 | 1061))
}

/// What was done.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Upgraded {
    /// Up to which one a hotel without a history was taken over.
    pub taken_over: Option<Version>,
    /// Those that were run, in that order.
    pub run: Vec<Version>,
}

/// A connection of its own, which nobody hurries.
fn connect(access: &DatabaseConfig) -> Result<Conn, UpgradeError> {
    let mut conn = Database::migration_conn(access)?;
    // The first is because each table that is made only if it is not there would be remarked upon. The second is what the
    // emulator's driver sees to, and without which a text that is too long is cut.
    conn.query_drop(
        "SET SESSION sql_notes = 0, sql_mode = CONCAT_WS(',', NULLIF(@@sql_mode, ''), 'IGNORE_SPACE,STRICT_TRANS_TABLES')",
    )?;
    Ok(conn)
}

/// Brings the database up to date.
///
/// # Errors
///
/// [`UpgradeError`], after which no hotel may open on it. Nothing was changed if it is one of those that say so, and else as
/// much as was done before it.
pub fn bring_up_to_date(
    access: &DatabaseConfig,
    backup: Option<&Backup>,
) -> Result<Upgraded, UpgradeError> {
    let mut conn = connect(access)?;
    lock(&mut conn)?;
    let scripts = scripts::all();
    let schema = Schema::read(&mut conn)?;
    let state = schema.state(&mut conn)?;
    let mut upgraded = Upgraded::default();
    let pending: Vec<&Script> = match state {
        State::Unknown(missing) => return Err(UpgradeError::Unknown(missing)),
        State::Empty => {
            tracing::info!("the database is new, and everything is made in it");
            history::prepare(&mut conn)?;
            scripts.iter().collect()
        }
        State::Managed => {
            let history = History::read(&mut conn)?;
            history.check(&scripts)?;
            let pending = history.pending(&scripts);
            copy(access, backup, &pending)?;
            pending
        }
        State::Known => {
            let (through, findings) = adopted(&scripts, &schema)?;
            let is_left = |script: &&Script| {
                script.version > through && !findings.done.contains(&script.version)
            };
            let pending: Vec<&Script> = scripts.iter().filter(is_left).collect();
            copy(access, backup, &pending)?;
            tracing::warn!(%through, "the database has no history: it is taken over as it is after this migration");
            if !findings.again.is_empty() {
                let again = listed(&findings.again);
                tracing::warn!(%again, "something of these is not there any more, and they are run again");
            }
            // It has nothing in it, or this would be a database with a history.
            conn.query_drop(format!("DROP TABLE IF EXISTS `{}`", history::TABLE))?;
            history::prepare(&mut conn)?;
            history::take_over(&mut conn, through)?;
            for script in &scripts {
                if findings.done.contains(&script.version) {
                    history::note(&mut conn, script, 0, true)?;
                }
            }
            upgraded.taken_over = Some(through);
            pending
        }
    };
    // All of them over one connection, as the emulator does, since what the first says of how it wants to be understood
    // holds for those after it too. It is not the one that has the lock.
    let mut work = connect(access)?;
    old_ranks::stand_in(&mut work, &schema, &pending)?;
    for script in pending {
        run(&mut work, &mut conn, script)?;
        upgraded.run.push(script.version);
    }
    let faults = Schema::read(&mut conn)?.faults()?;
    if !faults.is_empty() {
        return Err(UpgradeError::Contract(faults));
    }
    Ok(upgraded)
}

/// Makes a copy, if something is about to be done.
fn copy(
    access: &DatabaseConfig,
    backup: Option<&Backup>,
    pending: &[&Script],
) -> Result<(), UpgradeError> {
    if let (Some(backup), [first, .., last] | [first @ last]) = (backup, pending) {
        let versions = pending.iter().map(|script| script.version.to_string());
        let versions: Vec<String> = versions.collect();
        let why = format!("v{}-v{}", first.version, last.version);
        backup.make(access, &why, &versions)?;
    }
    Ok(())
}

/// Keeps others from doing the same. The database lets go of it when the connection ends.
fn lock(conn: &mut Conn) -> Result<(), UpgradeError> {
    let has: Option<Option<i32>> = conn.query_first(format!(
        "SELECT GET_LOCK(CONCAT('{LOCK}:', LEFT(DATABASE(), 40)), {PATIENCE})"
    ))?;
    if has.flatten() == Some(1) {
        Ok(())
    } else {
        Err(UpgradeError::Busy)
    }
}

/// Up to where a hotel without a history is taken over, and what is seen beyond that.
fn adopted(scripts: &[Script], schema: &Schema) -> Result<(Version, Findings), UpgradeError> {
    let first = scripts.iter().map(|script| script.version);
    let first = first.min().ok_or_else(|| {
        UpgradeError::Refused("there are no migrations in this program".to_owned())
    })?;
    let findings = evidence::look(scripts, |version| version > first, schema);
    Ok((findings.through.unwrap_or(first), findings))
}

/// Runs one, and writes down what came of it.
fn run(conn: &mut Conn, notes: &mut Conn, script: &Script) -> Result<(), UpgradeError> {
    let began = Instant::now();
    let done = match script.work {
        Work::Sql(text) => run_statements(conn, script.version, text),
        Work::Code(code) => code(conn).map_err(|error| UpgradeError::Coded {
            version: script.version,
            error: Box::new(error),
        }),
    };
    let took = began.elapsed().as_millis();
    let written = history::note(notes, script, took, done.is_ok());
    done?;
    written?;
    // These alone hold for no more than the one that says them.
    conn.query_drop(
        "SET SESSION autocommit = 1, foreign_key_checks = @@GLOBAL.foreign_key_checks, \
         sql_safe_updates = @@GLOBAL.sql_safe_updates",
    )?;
    tracing::info!(version = %script.version, "{} ({took} ms)", script.description);
    Ok(())
}

fn run_statements(conn: &mut Conn, version: Version, text: &str) -> Result<(), UpgradeError> {
    // All that can be undone is, if one of them fails.
    conn.query_drop("SET autocommit = 0")?;
    for (index, statement) in scripts::statements(text).enumerate() {
        let done = conn.query_iter(statement).and_then(|mut result| {
            while let Some(rows) = result.iter() {
                rows.into_iter().try_for_each(|row| row.map(drop))?;
            }
            Ok(())
        });
        if let Err(error) = done {
            // The connection may be what failed, and the statement is worth more to know than that.
            let _ = conn.query_drop("ROLLBACK");
            return Err(UpgradeError::Statement {
                version,
                number: index.saturating_add(1),
                statement: statement.chars().take(SHOWN).collect(),
                error,
            });
        }
    }
    conn.query_drop("COMMIT")?;
    Ok(())
}

/// Says how a database is, and what would be done with it. Nothing is changed.
///
/// # Errors
///
/// [`UpgradeError`] when it cannot be looked at, or its history does not go with the migrations there are.
pub fn status(access: &DatabaseConfig) -> Result<String, UpgradeError> {
    let mut conn = connect(access)?;
    let scripts = scripts::all();
    let schema = Schema::read(&mut conn)?;
    let mut told = String::new();
    let mut tell = |line: &str| {
        // Nothing keeps a text from being written to.
        let _ = writeln!(told, "{line}");
    };
    let named = |script: &Script| format!("V{} {}", script.version, script.description);
    match schema.state(&mut conn)? {
        State::Unknown(missing) => {
            tell("Schema state: UNKNOWN");
            tell("Compatible: no; Octane will not modify this database.");
            tell(&format!("It lacks: {}", missing.join(", ")));
        }
        State::Empty => {
            tell("Schema state: EMPTY");
            tell(&format!("Pending migrations: {}", scripts.len()));
        }
        State::Known => {
            let (through, findings) = adopted(&scripts, &schema)?;
            tell("Schema state: RECOGNISED_EXISTING");
            tell(&format!("Adoption: record baseline V{through}"));
            if !findings.done.is_empty() {
                tell(&format!(
                    "Already present in the schema beyond that: {}",
                    listed(&findings.done)
                ));
            }
            if !findings.again.is_empty() {
                tell(&format!(
                    "Missing from the schema, run again to restore it: {}",
                    listed(&findings.again)
                ));
            }
            let pending = scripts.iter().filter(|script| {
                script.version > through && !findings.done.contains(&script.version)
            });
            let pending: Vec<_> = pending.collect();
            tell(&format!("Pending migrations: {}", pending.len()));
            for script in &pending {
                tell(&format!("  - {}", named(script)));
            }
        }
        State::Managed => {
            let history = History::read(&mut conn)?;
            history.check(&scripts)?;
            tell("Schema state: MANAGED");
            tell(&format!(
                "Current version: {}",
                history.last().unwrap_or("(none)")
            ));
            let pending = history.pending(&scripts);
            tell(&format!("Pending migrations: {}", pending.len()));
            for script in &pending {
                tell(&format!("  - {}", named(script)));
            }
            let present = present(&scripts, &pending, &schema);
            if !present.is_empty() {
                tell(&format!(
                    "Pending but already present in the schema (--migrations=reconcile records them as applied): {}",
                    present.len()
                ));
                for script in &present {
                    tell(&format!("  = {}", named(script)));
                }
            }
            if pending.is_empty() {
                let faults = schema.faults()?;
                if !faults.is_empty() {
                    return Err(UpgradeError::Contract(faults));
                }
                tell("Runtime schema: compatible");
            }
        }
    }
    Ok(told)
}

/// Those that are not in the history although all is there that they make, up to the first of which something is not.
fn present<'a>(scripts: &[Script], pending: &[&'a Script], schema: &Schema) -> Vec<&'a Script> {
    let is_pending = |version| pending.iter().any(|script| script.version == version);
    let through = evidence::look(scripts, is_pending, schema).through;
    let pending = pending.iter().copied();
    pending
        .filter(|script| Some(script.version) <= through)
        .collect()
}

/// Writes down that those have been run that have been, by what is in the database. Says what it did.
///
/// # Errors
///
/// [`UpgradeError`] when there is no history, or it cannot be written to.
pub fn reconcile(access: &DatabaseConfig) -> Result<String, UpgradeError> {
    let (mut conn, scripts, schema) = managed(access)?;
    let history = History::read(&mut conn)?;
    let pending = history.pending(&scripts);
    let present = present(&scripts, &pending, &schema);
    if present.is_empty() {
        return Ok(
            "Nothing to reconcile: no pending migration's objects are already present.\n".into(),
        );
    }
    let mut told = String::new();
    conn.query_drop("START TRANSACTION")?;
    for script in &present {
        history::note(&mut conn, script, 0, true)?;
        let (version, description) = (script.version, &script.description);
        let _ = writeln!(
            told,
            "Recorded as applied without running: V{version} {description}"
        );
    }
    conn.query_drop("COMMIT")?;
    let _ = writeln!(
        told,
        "Reconciled {} migration(s). Run a normal startup to apply the rest.",
        present.len()
    );
    Ok(told)
}

/// Has the history say of each migration what that is now, and forgets those that failed, so that they are run again. Says
/// what it did.
///
/// # Errors
///
/// [`UpgradeError`] when there is no history, or it cannot be written to.
pub fn repair(access: &DatabaseConfig) -> Result<String, UpgradeError> {
    let (mut conn, scripts, _) = managed(access)?;
    let changed = history::mend(&mut conn, &scripts)?;
    Ok(format!(
        "Schema history repaired: {changed} line(s) changed. Run a normal startup to apply pending migrations.\n"
    ))
}

/// A database that has a history.
fn managed(access: &DatabaseConfig) -> Result<(Conn, Vec<Script>, Schema), UpgradeError> {
    let mut conn = connect(access)?;
    lock(&mut conn)?;
    let schema = Schema::read(&mut conn)?;
    match schema.state(&mut conn)? {
        State::Managed => Ok((conn, scripts::all(), schema)),
        State::Unknown(missing) => Err(UpgradeError::Unknown(missing)),
        State::Empty | State::Known => Err(UpgradeError::Refused(
            "the database has no history, and gets one when the hotel is opened".to_owned(),
        )),
    }
}

fn listed(versions: &[Version]) -> String {
    let versions: Vec<String> = versions.iter().map(ToString::to_string).collect();
    versions.join(", ")
}
