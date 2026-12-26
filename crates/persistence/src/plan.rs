//! Deciding what to run against a database that already holds somebody's hotel.
//!
//! This is the one decision in the crate that can destroy something. Everything it refuses, it
//! refuses because the alternative is running SQL against a live hotel on a false belief about what
//! is already in it, and no amount of care further down recovers from that. So it is a pure
//! function over two lists, and it is tested rather than trusted.

use crate::checksum::Checksum;
use crate::migration::Migration;
use crate::version::Version;

/// A migration the database says it has already run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Applied {
    /// Which migration.
    pub version: Version,
    /// The fingerprint recorded when it ran, if there is one.
    ///
    /// `None` for a migration this tool did not apply: one adopted from a database that was
    /// migrated by something else, or covered by a baseline. Its text cannot be checked against
    /// anything, and pretending otherwise would be worse than admitting it.
    pub checksum: Option<Checksum>,
}

/// What to do about a migration that is older than one already applied.
///
/// This happens for real with timestamped versions: two branches each add a migration, the older of
/// them merges second, and its version is already in the past.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutOfOrder {
    /// Refuse to run it. The default, and the reference implementation's behaviour — it leaves
    /// Flyway's `outOfOrder` unset, which refuses.
    ///
    /// The migration has to be given a new version. That is a nuisance, and the alternative is
    /// worse: a migration that runs after a later one has already run has been tested in an order
    /// no database will ever actually see.
    #[default]
    Refuse,
    /// Run it anyway, in version order among the pending ones.
    Allow,
}

/// Why a database cannot be migrated as it stands.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlanError {
    /// Two migrations claim the same version.
    #[error("two migrations claim version {version}: {first} and {second}")]
    Duplicate {
        /// The version they share.
        version: Version,
        /// One of them.
        first: String,
        /// The other.
        second: String,
    },
    /// A migration that was applied has been edited since.
    ///
    /// The database holds what the old text did; the file now says something else. Which of the two
    /// is wrong cannot be decided from here.
    #[error("migration {version} has changed since it ran: recorded {recorded}, found {found}")]
    Changed {
        /// Which migration.
        version: Version,
        /// What was recorded when it ran.
        recorded: Checksum,
        /// What the file fingerprints as now.
        found: Checksum,
    },
    /// The database says it ran a migration that is no longer here.
    ///
    /// Either somebody deleted it, or this build is older than the database it is pointed at —
    /// which is the dangerous one, because the migrations it is about to run may already have been
    /// superseded.
    #[error("the database has run migration {version}, which is not in this build")]
    Missing {
        /// Which migration the database has and this build does not.
        version: Version,
    },
    /// A pending migration is older than one already applied.
    #[error("migration {version} is older than {latest}, which has already run")]
    OutOfOrder {
        /// The pending migration.
        version: Version,
        /// The newest version the database has already run.
        latest: Version,
    },
}

/// What running the migrations would do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan<'a> {
    pending: Vec<&'a Migration>,
}

impl<'a> Plan<'a> {
    /// The migrations to run, oldest first.
    #[must_use]
    pub fn pending(&self) -> &[&'a Migration] {
        &self.pending
    }

    /// Whether the database is already up to date.
    #[must_use]
    pub fn is_up_to_date(&self) -> bool {
        self.pending.is_empty()
    }
}

/// Works out what to run, or why nothing can be.
///
/// Checks in this order, because each one makes the next meaningful: the migrations in this build
/// must make sense before the database is compared with them; the database must agree with the
/// build before anything is called pending; and only then is their order worth arguing about.
///
/// # Errors
///
/// The first [`PlanError`] that applies.
pub fn plan<'a>(
    available: &'a [Migration],
    applied: &[Applied],
    out_of_order: OutOfOrder,
) -> Result<Plan<'a>, PlanError> {
    let mut ordered: Vec<&Migration> = available.iter().collect();
    ordered.sort_by_key(|migration| migration.version());

    for pair in ordered.windows(2) {
        if let [first, second] = pair
            && first.version() == second.version()
        {
            return Err(PlanError::Duplicate {
                version: first.version(),
                first: first.file_name(),
                second: second.file_name(),
            });
        }
    }

    for record in applied {
        let found = ordered
            .iter()
            .find(|migration| migration.version() == record.version);

        let Some(migration) = found else {
            return Err(PlanError::Missing {
                version: record.version,
            });
        };

        if let Some(recorded) = record.checksum
            && recorded != migration.checksum()
        {
            return Err(PlanError::Changed {
                version: record.version,
                recorded,
                found: migration.checksum(),
            });
        }
    }

    let latest = applied.iter().map(|record| record.version).max();

    let pending: Vec<&Migration> = ordered
        .into_iter()
        .filter(|migration| {
            !applied
                .iter()
                .any(|record| record.version == migration.version())
        })
        .collect();

    if out_of_order == OutOfOrder::Refuse
        && let Some(latest) = latest
        && let Some(stale) = pending
            .iter()
            .find(|migration| migration.version() < latest)
    {
        return Err(PlanError::OutOfOrder {
            version: stale.version(),
            latest,
        });
    }

    Ok(Plan { pending })
}
