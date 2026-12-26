//! The fingerprint of a migration's text.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_persistence::checksum;

#[test]
fn the_same_text_fingerprints_the_same_way() {
    let sql = "ALTER TABLE users ADD COLUMN motto VARCHAR(38) NOT NULL DEFAULT '';";

    assert_eq!(checksum::of(sql), checksum::of(sql));
}

#[test]
fn different_text_fingerprints_differently() {
    assert_ne!(
        checksum::of("ALTER TABLE users ADD COLUMN motto VARCHAR(38);"),
        checksum::of("ALTER TABLE users ADD COLUMN motto VARCHAR(39);")
    );
}

/// The property that matters most in practice. A repository checked out on Windows ends its lines
/// `\r\n`; the same file on a build machine ends `\n`. Without this, moving between the two
/// invalidates every migration at once — and the obvious remedy, switching the checking off, is the
/// worst available outcome.
#[test]
fn a_windows_checkout_fingerprints_the_same_as_a_unix_one() {
    let unix = "CREATE TABLE a (id INT);\nCREATE TABLE b (id INT);\n";
    let windows = "CREATE TABLE a (id INT);\r\nCREATE TABLE b (id INT);\r\n";

    assert_eq!(checksum::of(unix), checksum::of(windows));
}

/// Editors add and remove a final newline freely. A hotel's startup must not depend on whether
/// somebody's did.
#[test]
fn blank_space_at_the_end_of_the_file_is_ignored() {
    let plain = "SELECT 1;";

    assert_eq!(checksum::of(plain), checksum::of("SELECT 1;\n"));
    assert_eq!(checksum::of(plain), checksum::of("SELECT 1;\n\n\n"));
    assert_eq!(checksum::of(plain), checksum::of("SELECT 1;  \t\r\n"));
}

/// Whitespace inside the file is part of the text, because a change to it may be a change to a
/// string literal that ends up in the database.
#[test]
fn whitespace_inside_the_file_is_part_of_it() {
    assert_ne!(
        checksum::of("INSERT INTO texts VALUES ('hello world');"),
        checksum::of("INSERT INTO texts VALUES ('hello  world');")
    );
    assert_ne!(
        checksum::of("SELECT 1;\nSELECT 2;"),
        checksum::of("SELECT 1;\n\nSELECT 2;")
    );
}

#[test]
fn a_fingerprint_reads_as_hexadecimal() {
    let printed = checksum::of("SELECT 1;").to_string();

    assert_eq!(printed.len(), 16, "{printed}");
    assert!(printed.chars().all(|c| c.is_ascii_hexdigit()), "{printed}");
}

#[test]
fn a_fingerprint_survives_being_stored_and_read_back() {
    let original = checksum::of("SELECT 1;");

    assert_eq!(
        polaris_persistence::Checksum::from_raw(original.get()),
        original
    );
}

/// An empty migration is not the same as one with a statement in it.
#[test]
fn an_empty_migration_has_its_own_fingerprint() {
    assert_ne!(checksum::of(""), checksum::of("SELECT 1;"));
    assert_eq!(checksum::of(""), checksum::of("\n\n   \n"));
}
