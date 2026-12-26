//! The single-sign-on ticket.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_session::ticket::{self, GUARD_LENGTH, MAX_LENGTH, TicketError};

/// The guard is the looser of the two limits, which is why it never has an effect. Checked at
/// compile time, so it cannot quietly stop being true.
const _: () = assert!(GUARD_LENGTH > MAX_LENGTH);

#[test]
fn spaces_are_stripped_before_a_ticket_is_looked_at() {
    let ticket = ticket::validate(" abc 123 ").expect("a usable ticket");

    assert_eq!(ticket.as_str(), "abc123");
}

#[test]
fn a_ticket_that_is_nothing_but_spaces_is_empty() {
    assert_eq!(ticket::validate("    "), Err(TicketError::Empty));
    assert_eq!(ticket::validate(""), Err(TicketError::Empty));
}

/// The reference implementation checks a ticket against two different limits; the stricter one is
/// the only one that ever bites.
#[test]
fn the_stricter_of_the_two_limits_is_the_one_that_applies() {
    let at_limit = "t".repeat(MAX_LENGTH);
    let over = "t".repeat(MAX_LENGTH + 1);

    assert!(ticket::validate(&at_limit).is_ok());
    assert_eq!(ticket::validate(&over), Err(TicketError::TooLong));
}

/// A ticket is a credential. A type whose `Debug` prints one will print one into a log sooner or
/// later, whatever every call site does today.
#[test]
fn a_ticket_never_prints_itself() {
    let secret = "super-secret-sso-ticket";
    let ticket = ticket::validate(secret).expect("a usable ticket");

    let printed = format!("{ticket:?}");

    assert!(!printed.contains(secret), "the ticket leaked: {printed}");
    assert!(printed.contains("redacted"), "{printed}");
    assert!(
        printed.contains(&secret.len().to_string()),
        "the length is useful and is not the secret: {printed}"
    );
}

/// Counted in characters rather than bytes, as the reference implementation's `String.length()`
/// does, so a ticket of accented characters is not refused for being long in UTF-8.
#[test]
fn the_length_is_counted_in_characters() {
    let accented = "é".repeat(MAX_LENGTH);

    assert!(
        accented.len() > MAX_LENGTH,
        "it is longer than that in bytes"
    );
    assert!(ticket::validate(&accented).is_ok());
}
