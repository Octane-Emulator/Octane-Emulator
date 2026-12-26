//! A migration's version.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_persistence::version::{DIGITS, Version, VersionError};

#[test]
fn a_version_reads_as_the_moment_it_spells() {
    let version = Version::parse("20261224160000").expect("a plausible moment");

    assert_eq!(version.year(), 2026);
    assert_eq!(version.month(), 12);
    assert_eq!(version.day(), 24);
    assert_eq!(version.hour(), 16);
    assert_eq!(version.minute(), 0);
    assert_eq!(version.second(), 0);
}

/// A version prints as it was written, leading zeros and all, or it would not name the file it came
/// from.
#[test]
fn a_version_prints_as_it_was_written() {
    for text in ["20261224160000", "20000101000000", "20260518000000"] {
        let version = Version::parse(text).expect("a plausible moment");
        assert_eq!(version.to_string(), text);
    }
}

#[test]
fn a_version_must_be_exactly_fourteen_digits() {
    assert_eq!(Version::parse("2026122416000"), Err(VersionError::Length));
    assert_eq!(Version::parse("202612241600000"), Err(VersionError::Length));
    assert_eq!(Version::parse(""), Err(VersionError::Length));
    assert_eq!(DIGITS, 14);
}

#[test]
fn a_version_must_be_digits() {
    assert_eq!(
        Version::parse("2026122416000x"),
        Err(VersionError::NotDigits)
    );
    assert_eq!(
        Version::parse("2026-12-24 160"),
        Err(VersionError::NotDigits)
    );
    assert_eq!(
        Version::parse("+2026122416000"),
        Err(VersionError::NotDigits)
    );
}

/// A version is what migrations are *ordered* by, so a typo in the month puts one in the wrong
/// place. Catching it at startup beats finding out afterwards.
#[test]
fn digits_that_are_not_a_moment_are_refused() {
    let cases = [
        ("19991224160000", "the year"),
        ("21011224160000", "the year"),
        ("20261324160000", "the month"),
        ("20260024160000", "the month"),
        ("20261232160000", "the day"),
        ("20261200160000", "the day"),
        ("20261224240000", "the hour"),
        ("20261224166000", "the minute"),
        ("20261224160060", "the second"),
    ];

    for (text, field) in cases {
        assert_eq!(
            Version::parse(text),
            Err(VersionError::Implausible { field }),
            "{text} should be refused for {field}"
        );
    }
}

/// The day is checked against 31, not against the month: this is a guard against a typo in
/// something used for ordering, not a calendar.
#[test]
fn the_day_is_not_checked_against_the_month() {
    assert!(
        Version::parse("20260231120000").is_ok(),
        "31 February passes"
    );
}

#[test]
fn versions_sort_chronologically() {
    let first = Version::parse("20260518000000").expect("valid");
    let later = Version::parse("20260518000100").expect("valid");
    let latest = Version::parse("20261224160000").expect("valid");

    assert!(first < later);
    assert!(later < latest);
}
