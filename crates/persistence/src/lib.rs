//! The database: what the hotel's schema is, and how it gets there.
//!
//! A hotel's database is the one thing in it that cannot be rebuilt by restarting. Every rule in
//! this crate exists because the alternative is running SQL against somebody's live hotel on a
//! false belief about what is already in it.
//!
//! - [`version`] is what migrations are ordered by: the moment one was written.
//! - [`checksum`] is how a migration edited after it ran becomes a startup failure rather than a
//!   silent divergence.
//! - [`migration`] is a migration's identity, read from its file name.
//! - [`plan`](mod@plan) decides what to run, and is the part worth reading twice.
//! - [`database`] is the pool the hotel reads through, and the separate connection migrations use.
//! - [`history`] is what the database says has been done to it.
//! - [`runner`] does what [`plan`](mod@plan) decided.
//! - [`slow`] says which statements took long.
//!
//! # Compatibility with an existing hotel
//!
//! A hotel being moved to this server already has a database, migrated by Flyway, with a
//! `flyway_schema_history` table in it. This crate does not pretend to be Flyway: its fingerprints
//! are its own, and it cannot reproduce Flyway's for migrations Flyway applied.
//!
//! So an existing history is *adopted* rather than reinterpreted. The versions it names are taken
//! as applied, with [`Applied::checksum`](plan::Applied::checksum) left `None` — their text cannot
//! be verified, and recording a fingerprint that was never checked would be a lie that looks like a
//! guarantee. Migrations applied from here on carry one.
//!
//! The alternative, reimplementing Flyway's checksum from its documentation, was rejected: it could
//! not be verified against a real Flyway-migrated database from here, and getting it wrong means
//! either re-running migrations on a live hotel or refusing to start one that is perfectly healthy.

pub mod checksum;
pub mod database;
pub mod history;
pub mod migration;
pub mod plan;
pub mod runner;
pub mod slow;
pub mod version;

pub use checksum::Checksum;
pub use database::{
    Database, DatabaseConfig, DatabaseError, Isolation, PoolSizes, PoolUse, Prepared, Tls,
};
pub use history::{History, HistoryError, Unfinished};
pub use migration::{Migration, NameError};
pub use plan::{Applied, OutOfOrder, Plan, PlanError, plan};
pub use runner::{MigrateError, Report, migrate};
pub use slow::Slowness;
pub use version::{Version, VersionError};
