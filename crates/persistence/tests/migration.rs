//! A migration's identity, read from its file name.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_persistence::migration::{self, NameError};
use polaris_persistence::version::VersionError;
use polaris_persistence::{Migration, Version};

/// File names taken from the reference implementation's migration directory, so the parser is held
/// to names that really exist rather than to ones invented to suit it.
const REAL_NAMES: &[&str] = &[
    "V20260518000000__base_database.sql",
    "V20260518000100__polaris_tables.sql",
    "V20260518000200__polaris_shared_table_columns.sql",
    "V20260821150000__catalog_live_sync_source.sql",
    "V20261003100000__command_feedback_texts.sql",
    "V20261031150000__hot_table_index_cleanup.sql",
    "V20261224130000__room_text_lengths.sql",
    "V20261224160000__group_room_moderation_options.sql",
];

#[test]
fn every_real_migration_name_parses() {
    for name in REAL_NAMES {
        let (version, description) =
            migration::parse_file_name(name).unwrap_or_else(|error| panic!("{name}: {error}"));

        assert!(!description.is_empty(), "{name}");
        assert_eq!(
            format!("V{version}__{description}.sql"),
            *name,
            "the name should be reconstructible"
        );
    }
}

#[test]
fn a_migration_keeps_its_version_description_and_fingerprint() {
    let one = Migration::new("V20261224160000__room_text_lengths.sql", "SELECT 1;")
        .expect("a valid migration");

    assert_eq!(
        one.version(),
        Version::parse("20261224160000").expect("valid")
    );
    assert_eq!(one.description(), "room_text_lengths");
    assert_eq!(one.file_name(), "V20261224160000__room_text_lengths.sql");
    assert_eq!(
        one.checksum(),
        polaris_persistence::checksum::of("SELECT 1;")
    );
}

/// A migration directory also holds a README. Walking one has to tell "not a migration" apart from
/// "a migration, and it is wrong", or a stray file becomes a startup failure.
#[test]
fn a_file_that_is_not_a_migration_says_so() {
    assert_eq!(
        migration::parse_file_name("README.md"),
        Err(NameError::NotAMigration)
    );
    assert_eq!(
        migration::parse_file_name(".gitkeep"),
        Err(NameError::NotAMigration)
    );
    assert_eq!(
        migration::parse_file_name("R__repeatable.sql"),
        Err(NameError::NotAMigration),
        "repeatable migrations are not a thing here"
    );
}

#[test]
fn a_migration_that_is_wrong_says_how() {
    assert_eq!(
        migration::parse_file_name("V20261224160000__room_text_lengths.txt"),
        Err(NameError::NotSql)
    );
    assert_eq!(
        migration::parse_file_name("V2026122416__short.sql"),
        Err(NameError::Version(VersionError::NotDigits)),
        "the first fourteen characters are what is read as a version"
    );
    assert_eq!(
        migration::parse_file_name("V20261324160000__bad_month.sql"),
        Err(NameError::Version(VersionError::Implausible {
            field: "the month"
        }))
    );
    assert_eq!(
        migration::parse_file_name("V20261224160000_one_underscore.sql"),
        Err(NameError::NoSeparator)
    );
    assert_eq!(
        migration::parse_file_name("V20261224160000__.sql"),
        Err(NameError::NoDescription)
    );
    assert_eq!(
        migration::parse_file_name("V20261224160000__room text lengths.sql"),
        Err(NameError::BadDescription)
    );
    assert_eq!(
        migration::parse_file_name("V20261224160000__room-text-lengths.sql"),
        Err(NameError::BadDescription),
        "the repository's convention is underscores"
    );
}

/// A name too short to hold a version must be refused rather than panic on the slice.
#[test]
fn a_name_shorter_than_a_version_is_refused() {
    assert_eq!(
        migration::parse_file_name("V1.sql"),
        Err(NameError::Version(VersionError::Length))
    );
    assert_eq!(
        migration::parse_file_name("V.sql"),
        Err(NameError::Version(VersionError::Length))
    );
}
