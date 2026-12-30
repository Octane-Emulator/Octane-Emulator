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
//! - [`pool`] has the connections, and closes those that are not needed.
//! - [`history`] is what the database says has been done to it.
//! - [`runner`] does what [`plan`](mod@plan) decided.
//! - [`slow`] says which statements took long.
//!
//! # Compatibility with an existing hotel
//!
//! What the emulator's own migrations have done, and still have to do, is no matter of this crate: `upgrade` in the server
//! runs them as Flyway does, with its history and its sums. This crate is for the hotel's own.
//!
//! Where there is a `flyway_schema_history`, the versions in it are taken as applied, with
//! [`Applied::checksum`](plan::Applied::checksum) left `None`: their text is not looked at here, and recording a fingerprint
//! that was never checked would be a lie that looks like a guarantee. Migrations applied from here on carry one.

pub mod checksum;
pub mod database;
pub mod history;
pub mod migration;
pub mod plan;
pub mod pool;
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
pub use pool::{Lifetimes, PooledConn};
pub use runner::{MigrateError, Report, migrate};
pub use slow::Slowness;
pub use version::{Version, VersionError};
