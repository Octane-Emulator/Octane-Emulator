//! What running the migrations would do to a database that already holds somebody's hotel.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_persistence::plan::{Applied, OutOfOrder, PlanError};
use polaris_persistence::{Migration, Version, checksum, plan};

fn version(text: &str) -> Version {
    Version::parse(text).expect("a plausible moment")
}

fn migration(text: &str, body: &str) -> Migration {
    Migration::new(&format!("V{text}__step.sql"), body).expect("a valid migration")
}

/// Three migrations, a minute apart, as a repository would have them.
fn three() -> Vec<Migration> {
    vec![
        migration("20260518000000", "CREATE TABLE a (id INT);"),
        migration("20260518000100", "CREATE TABLE b (id INT);"),
        migration("20260518000200", "CREATE TABLE c (id INT);"),
    ]
}

fn applied(text: &str, body: &str) -> Applied {
    Applied {
        version: version(text),
        checksum: Some(checksum::of(body)),
    }
}

#[test]
fn an_empty_database_runs_everything_oldest_first() {
    let available = three();

    let plan = plan(&available, &[], OutOfOrder::Refuse).expect("a plan");

    let versions: Vec<_> = plan
        .pending()
        .iter()
        .map(|migration| migration.version())
        .collect();
    assert_eq!(
        versions,
        [
            version("20260518000000"),
            version("20260518000100"),
            version("20260518000200")
        ]
    );
    assert!(!plan.is_up_to_date());
}

#[test]
fn a_database_that_has_them_all_runs_nothing() {
    let available = three();
    let history = [
        applied("20260518000000", "CREATE TABLE a (id INT);"),
        applied("20260518000100", "CREATE TABLE b (id INT);"),
        applied("20260518000200", "CREATE TABLE c (id INT);"),
    ];

    let plan = plan(&available, &history, OutOfOrder::Refuse).expect("a plan");

    assert!(plan.is_up_to_date());
    assert_eq!(plan.pending().len(), 0, "nothing left to run");
}

#[test]
fn a_database_part_way_through_runs_only_what_is_left() {
    let available = three();
    let history = [applied("20260518000000", "CREATE TABLE a (id INT);")];

    let plan = plan(&available, &history, OutOfOrder::Refuse).expect("a plan");

    assert_eq!(plan.pending().len(), 2);
    assert_eq!(
        plan.pending().first().map(|m| m.version()),
        Some(version("20260518000100"))
    );
}

/// Editing a migration that has already run is the silent failure this whole mechanism exists to
/// make loud: the database holds what the old text did, and every reader of the file believes the
/// new text.
#[test]
fn a_migration_edited_after_it_ran_stops_everything() {
    let available = three();
    let history = [applied("20260518000000", "CREATE TABLE a (id BIGINT);")];

    let error = plan(&available, &history, OutOfOrder::Refuse).expect_err("refused");

    assert!(
        matches!(error, PlanError::Changed { version: v, .. } if v == version("20260518000000")),
        "{error}"
    );
}

/// A history adopted from a database migrated by something else records no fingerprint, because
/// none can be verified. That must not be read as "it matches".
#[test]
fn an_adopted_migration_is_not_checked_against_its_text() {
    let available = three();
    let history = [Applied {
        version: version("20260518000000"),
        checksum: None,
    }];

    let plan = plan(&available, &history, OutOfOrder::Refuse).expect("a plan");

    assert_eq!(plan.pending().len(), 2);
}

/// The dangerous direction: this build is older than the database it is pointed at, so the
/// migrations it is about to run may already have been superseded.
#[test]
fn a_database_ahead_of_this_build_stops_everything() {
    let available = three();
    let history = [applied(
        "20270101000000",
        "something this build has never seen",
    )];

    let error = plan(&available, &history, OutOfOrder::Refuse).expect_err("refused");

    assert!(
        matches!(error, PlanError::Missing { version: v } if v == version("20270101000000")),
        "{error}"
    );
}

/// Two branches each add a migration and the older one merges second. Running it now would run it
/// in an order no database will ever see again, so by default it is refused.
#[test]
fn a_migration_older_than_one_already_run_is_refused() {
    let mut available = three();
    available.push(migration("20260518000050", "CREATE TABLE late (id INT);"));
    let history = [
        applied("20260518000000", "CREATE TABLE a (id INT);"),
        applied("20260518000100", "CREATE TABLE b (id INT);"),
    ];

    let error = plan(&available, &history, OutOfOrder::Refuse).expect_err("refused");

    assert!(
        matches!(
            error,
            PlanError::OutOfOrder { version: v, latest }
                if v == version("20260518000050") && latest == version("20260518000100")
        ),
        "{error}"
    );
}

#[test]
fn an_out_of_order_migration_can_be_allowed_on_purpose() {
    let mut available = three();
    available.push(migration("20260518000050", "CREATE TABLE late (id INT);"));
    let history = [
        applied("20260518000000", "CREATE TABLE a (id INT);"),
        applied("20260518000100", "CREATE TABLE b (id INT);"),
    ];

    let plan = plan(&available, &history, OutOfOrder::Allow).expect("a plan");

    assert_eq!(
        plan.pending().first().map(|m| m.version()),
        Some(version("20260518000050")),
        "it runs first among the pending, in version order"
    );
    assert_eq!(plan.pending().len(), 2);
}

#[test]
fn refusing_out_of_order_is_the_default() {
    assert_eq!(OutOfOrder::default(), OutOfOrder::Refuse);
}

/// Two migrations claiming one version is a mistake in this build, not in the database, and it is
/// caught before the database is even looked at.
#[test]
fn two_migrations_with_one_version_stop_everything() {
    let available = vec![
        Migration::new("V20260518000000__one.sql", "SELECT 1;").expect("valid"),
        Migration::new("V20260518000000__two.sql", "SELECT 2;").expect("valid"),
    ];

    let error = plan(&available, &[], OutOfOrder::Refuse).expect_err("refused");

    assert!(
        matches!(error, PlanError::Duplicate { version: v, .. } if v == version("20260518000000")),
        "{error}"
    );
}

/// The build is checked before the database, because comparing a database with a build that
/// contradicts itself would report the wrong fault.
#[test]
fn the_build_is_checked_before_the_database() {
    let available = vec![
        Migration::new("V20260518000000__one.sql", "SELECT 1;").expect("valid"),
        Migration::new("V20260518000000__two.sql", "SELECT 2;").expect("valid"),
    ];
    let history = [applied("20270101000000", "a migration this build lacks")];

    let error = plan(&available, &history, OutOfOrder::Refuse).expect_err("refused");

    assert!(
        matches!(error, PlanError::Duplicate { .. }),
        "the duplicate should be reported, not the missing migration: {error}"
    );
}

/// A pending migration is not compared with anything, so a repository may hold one that has not run
/// yet without that being a fault.
#[test]
fn a_migration_that_has_not_run_yet_is_not_a_fault() {
    let available = three();
    let history = [applied("20260518000000", "CREATE TABLE a (id INT);")];

    assert!(plan(&available, &history, OutOfOrder::Refuse).is_ok());
}
