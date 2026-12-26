//! What the database says has been done to it.
//!
//! # Why a migration is recorded before it runs
//!
//! MariaDB does not roll DDL back. Every `ALTER TABLE` commits as it goes, so a migration of five
//! statements that fails on the third has applied two of them and there is no undo. A record
//! written only on success would leave that database looking untouched by a migration that half
//! happened — and the next startup would run the whole thing again, over the half that is already
//! there.
//!
//! So the attempt is written first and marked successful afterwards. A row that is not marked
//! successful is a database somebody has to look at, and [`History::unfinished`] is how a startup
//! finds out before it makes things worse.

use mysql::params;
use mysql::prelude::Queryable;

use crate::checksum::Checksum;
use crate::migration::Migration;
use crate::plan::Applied;
use crate::version::Version;

/// The table this crate records its work in.
pub const TABLE: &str = "polaris_schema_history";

/// The table Flyway recorded the reference implementation's work in.
pub const FLYWAY_TABLE: &str = "flyway_schema_history";

/// Why the history could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    /// The database refused a statement.
    #[error("the schema history could not be read or written: {0}")]
    Driver(#[from] mysql::Error),
    /// A row in the history is not a version this build understands.
    #[error("the schema history holds `{raw}`, which is not a version: {source}")]
    BadVersion {
        /// What was in the row.
        raw: String,
        /// Why it could not be read.
        #[source]
        source: crate::version::VersionError,
    },
}

/// A migration that was started and never marked finished.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unfinished {
    /// Which migration.
    pub version: Version,
    /// What it says it does.
    pub description: String,
}

/// Reads and writes the schema history on one connection.
///
/// Generic over the connection, because migrations run on one of their own — see
/// [`Database::migration_conn`](crate::database::Database::migration_conn).
#[derive(Debug)]
pub struct History<'a, C> {
    conn: &'a mut C,
}

impl<'a, C: Queryable> History<'a, C> {
    /// Works on this connection.
    pub fn new(conn: &'a mut C) -> Self {
        Self { conn }
    }

    /// Creates the history table if it is not there, and quiets the Notes MariaDB emits for the
    /// `IF NOT EXISTS` that migrations are written with.
    ///
    /// The reference implementation does the same on every migration connection; without it a run
    /// of additive migrations produces one Note per statement it skipped, which buries anything
    /// worth reading.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Driver`] if the database refuses.
    pub fn prepare(&mut self) -> Result<(), HistoryError> {
        self.conn.query_drop("SET SESSION sql_notes = 0")?;
        self.conn.query_drop(format!(
            "CREATE TABLE IF NOT EXISTS `{TABLE}` (
                `version` BIGINT UNSIGNED NOT NULL,
                `description` VARCHAR(200) NOT NULL,
                `checksum` BIGINT UNSIGNED NULL,
                `started_at` TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
                `finished_at` TIMESTAMP NULL DEFAULT NULL,
                `succeeded` TINYINT(1) NOT NULL DEFAULT 0,
                PRIMARY KEY (`version`)
            ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4"
        ))?;
        Ok(())
    }

    /// The migrations the database has finished, for handing to
    /// [`plan`](crate::plan::plan).
    ///
    /// # Errors
    ///
    /// [`HistoryError`] if the table cannot be read, or holds a version this build cannot read.
    pub fn applied(&mut self) -> Result<Vec<Applied>, HistoryError> {
        let rows: Vec<(u64, Option<u64>)> = self.conn.query(format!(
            "SELECT `version`, `checksum` FROM `{TABLE}` WHERE `succeeded` = 1 ORDER BY `version`"
        ))?;

        rows.into_iter()
            .map(|(version, checksum)| {
                Ok(Applied {
                    version: read_version(version)?,
                    checksum: checksum.map(Checksum::from_raw),
                })
            })
            .collect()
    }

    /// Migrations that were started and never finished.
    ///
    /// Anything here means a database that is part way through a migration that cannot be undone.
    /// A startup that finds one must stop: running the rest would build on a schema nobody has
    /// checked.
    ///
    /// # Errors
    ///
    /// [`HistoryError`] if the table cannot be read.
    pub fn unfinished(&mut self) -> Result<Vec<Unfinished>, HistoryError> {
        let rows: Vec<(u64, String)> = self.conn.query(format!(
            "SELECT `version`, `description` FROM `{TABLE}` WHERE `succeeded` = 0 ORDER BY `version`"
        ))?;

        rows.into_iter()
            .map(|(version, description)| {
                Ok(Unfinished {
                    version: read_version(version)?,
                    description,
                })
            })
            .collect()
    }

    /// Writes down that a migration is about to run.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Driver`] if the row cannot be written.
    pub fn start(&mut self, migration: &Migration) -> Result<(), HistoryError> {
        self.conn.exec_drop(
            format!(
                "INSERT INTO `{TABLE}` (`version`, `description`, `checksum`, `succeeded`)
                 VALUES (:version, :description, :checksum, 0)"
            ),
            params! {
                "version" => migration.version().get(),
                "description" => migration.description(),
                "checksum" => migration.checksum().get(),
            },
        )?;
        Ok(())
    }

    /// Marks a migration as having finished.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Driver`] if the row cannot be written.
    pub fn finish(&mut self, migration: &Migration) -> Result<(), HistoryError> {
        self.conn.exec_drop(
            format!(
                "UPDATE `{TABLE}` SET `succeeded` = 1, `finished_at` = CURRENT_TIMESTAMP
                 WHERE `version` = :version"
            ),
            params! { "version" => migration.version().get() },
        )?;
        Ok(())
    }

    /// Whether this database was migrated by Flyway.
    ///
    /// # Errors
    ///
    /// [`HistoryError::Driver`] if the question cannot be asked.
    pub fn has_flyway_history(&mut self) -> Result<bool, HistoryError> {
        let found: Option<u64> = self.conn.query_first(format!(
            "SELECT COUNT(*) FROM `information_schema`.`tables`
             WHERE `table_schema` = DATABASE() AND `table_name` = '{FLYWAY_TABLE}'"
        ))?;
        Ok(found.is_some_and(|count| count > 0))
    }

    /// Takes a Flyway history as this crate's own, recording each version it names as applied with
    /// no fingerprint.
    ///
    /// No fingerprint, because Flyway's cannot be reproduced here and writing one that was never
    /// checked would be a lie shaped like a guarantee. Existing rows are left alone, so adopting
    /// twice is harmless.
    ///
    /// Returns how many versions were taken over.
    ///
    /// # Errors
    ///
    /// [`HistoryError`] if either table cannot be read or written.
    pub fn adopt_flyway(&mut self) -> Result<usize, HistoryError> {
        if !self.has_flyway_history()? {
            return Ok(0);
        }

        // Flyway's version is a dotted string; only the timestamp-shaped ones are this project's,
        // and its baseline row carries no version at all.
        let rows: Vec<(Option<String>, String)> = self.conn.query(format!(
            "SELECT `version`, `description` FROM `{FLYWAY_TABLE}`
             WHERE `success` = 1 ORDER BY `installed_rank`"
        ))?;

        let mut adopted = 0;
        for (version, description) in rows {
            let Some(version) = version.as_deref().and_then(|raw| Version::parse(raw).ok()) else {
                continue;
            };

            self.conn.exec_drop(
                format!(
                    "INSERT IGNORE INTO `{TABLE}`
                     (`version`, `description`, `checksum`, `finished_at`, `succeeded`)
                     VALUES (:version, :description, NULL, CURRENT_TIMESTAMP, 1)"
                ),
                params! {
                    "version" => version.get(),
                    "description" => truncated(&description),
                },
            )?;
            adopted += 1;
        }

        Ok(adopted)
    }
}

/// Reads a version out of the number the history stores it as.
fn read_version(raw: u64) -> Result<Version, HistoryError> {
    let text = format!("{raw:014}");
    Version::parse(&text).map_err(|source| HistoryError::BadVersion { raw: text, source })
}

/// Cuts a description to what the column holds, on a character boundary.
fn truncated(description: &str) -> String {
    description.chars().take(200).collect()
}
