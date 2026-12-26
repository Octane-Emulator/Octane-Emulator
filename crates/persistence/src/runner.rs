//! Running the migrations a database is missing.
//!
//! Everything that decides *whether* to run anything is in [`plan`](mod@crate::plan). This module does
//! as it is told, in the order it is told, and stops at the first thing that goes wrong — which on
//! MariaDB means stopping with the database part way through a migration, because DDL does not roll
//! back. The history row written before each migration is what makes that state visible to the next
//! startup instead of invisible.

use std::io;

use mysql::prelude::Queryable;

use crate::database::{Database, DatabaseConfig, DatabaseError};
use crate::history::{History, HistoryError, Unfinished};
use crate::migration::Migration;
use crate::plan::{OutOfOrder, PlanError, plan};
use crate::version::Version;

/// What a migration run did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// How many versions were taken over from a Flyway history.
    pub adopted: usize,
    /// Which migrations ran, oldest first.
    pub applied: Vec<Version>,
}

impl Report {
    /// Whether anything was run.
    #[must_use]
    pub fn changed_anything(&self) -> bool {
        self.adopted > 0 || !self.applied.is_empty()
    }
}

/// Why a database could not be brought up to date.
#[derive(Debug, thiserror::Error)]
pub enum MigrateError {
    /// The database is part way through a migration from an earlier run.
    ///
    /// Nothing is run: the schema is in a state nobody has checked, and the migrations that follow
    /// were written against a schema that was finished.
    #[error(
        "the database is part way through {} migration(s) from an earlier run, starting with {}; \
         it has to be looked at by hand before anything else runs",
        unfinished.len(),
        unfinished.first().map_or_else(|| "?".to_owned(), |first| first.version.to_string())
    )]
    Unfinished {
        /// What was started and never finished.
        unfinished: Vec<Unfinished>,
    },
    /// The build and the database disagree about what has been done.
    #[error(transparent)]
    Plan(#[from] PlanError),
    /// The history could not be read or written.
    #[error(transparent)]
    History(#[from] HistoryError),
    /// The database could not be reached.
    #[error(transparent)]
    Database(#[from] DatabaseError),
    /// A migration's text could not be read.
    #[error("migration {version} could not be read: {source}")]
    Script {
        /// Which migration.
        version: Version,
        /// Why not.
        #[source]
        source: io::Error,
    },
    /// A migration failed part way through.
    ///
    /// MariaDB has already committed whatever statements ran before the one that failed. The
    /// migration stays recorded as unfinished, so the next startup refuses rather than running the
    /// rest on top.
    #[error(
        "migration {version} failed part way through and MariaDB cannot undo what it did: {source}"
    )]
    Statement {
        /// Which migration.
        version: Version,
        /// What the database said.
        #[source]
        source: mysql::Error,
    },
}

/// Brings a database up to date.
///
/// `read_script` is given each migration that is about to run and returns its text. It is called
/// only for migrations that will run, so a hotel that is up to date reads no SQL at all — which
/// matters when one of the files is three megabytes.
///
/// # Errors
///
/// [`MigrateError`], and the database is left wherever the failure left it. On MariaDB that can be
/// part way through a migration; the history says which one.
pub fn migrate<R>(
    config: &DatabaseConfig,
    migrations: &[Migration],
    mut read_script: R,
    out_of_order: OutOfOrder,
) -> Result<Report, MigrateError>
where
    R: FnMut(&Migration) -> io::Result<String>,
{
    let mut conn = Database::migration_conn(config)?;
    let mut report = Report::default();

    {
        let mut history = History::new(&mut conn);
        history.prepare()?;
        report.adopted = history.adopt_flyway()?;

        let unfinished = history.unfinished()?;
        if !unfinished.is_empty() {
            return Err(MigrateError::Unfinished { unfinished });
        }
    }

    let applied = History::new(&mut conn).applied()?;
    let plan = plan(migrations, &applied, out_of_order)?;

    for migration in plan.pending() {
        let sql = read_script(migration).map_err(|source| MigrateError::Script {
            version: migration.version(),
            source,
        })?;

        History::new(&mut conn).start(migration)?;

        run_script(&mut conn, &sql).map_err(|source| MigrateError::Statement {
            version: migration.version(),
            source,
        })?;

        History::new(&mut conn).finish(migration)?;
        report.applied.push(migration.version());

        tracing::info!(version = %migration.version(), description = migration.description(), "migrated");
    }

    Ok(report)
}

/// Sends a whole migration file and reads every result set it produces.
///
/// The sets have to be drained even though nothing wants them: a connection with an unread result
/// set on it refuses the next statement.
fn run_script(conn: &mut mysql::Conn, sql: &str) -> Result<(), mysql::Error> {
    let mut result = conn.query_iter(sql)?;

    while let Some(set) = result.iter() {
        for row in set {
            row?;
        }
    }

    Ok(())
}
