//! What must hold before a login counts, and in what order it is decided.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use polaris_session::handshake::{LoginAttempt, Policy, Refusal, admit};
use polaris_session::release::DEFAULT_ALLOWED;
use polaris_session::ticket::TicketError;

fn attempt(ticket: &str) -> LoginAttempt<'_> {
    LoginAttempt {
        release: DEFAULT_ALLOWED,
        encrypted: false,
        already_authenticated: false,
        ticket,
        login_blocked: false,
    }
}

#[test]
fn an_ordinary_login_is_admitted_and_its_ticket_comes_back() {
    let admitted = admit(&attempt(" my-sso ticket "), &Policy::default());

    assert_eq!(
        admitted.expect("admitted").as_str(),
        "my-ssoticket",
        "normalised on the way through"
    );
}

#[test]
fn a_client_without_encryption_is_refused_when_the_hotel_requires_it() {
    let policy = Policy {
        encryption_required: true,
        ..Policy::default()
    };

    assert_eq!(
        admit(&attempt("ticket"), &policy),
        Err(Refusal::EncryptionRequired)
    );

    let encrypted = LoginAttempt {
        encrypted: true,
        ..attempt("ticket")
    };
    assert!(admit(&encrypted, &policy).is_ok());
}

#[test]
fn a_client_announcing_an_unknown_release_is_refused() {
    let unknown = LoginAttempt {
        release: "NITRO-9-9-9",
        ..attempt("ticket")
    };
    let silent = LoginAttempt {
        release: "",
        ..attempt("ticket")
    };

    assert_eq!(
        admit(&unknown, &Policy::default()),
        Err(Refusal::UnknownRelease)
    );
    assert_eq!(
        admit(&silent, &Policy::default()),
        Err(Refusal::UnknownRelease)
    );
}

#[test]
fn an_unusable_ticket_is_refused_as_such() {
    assert_eq!(
        admit(&attempt("   "), &Policy::default()),
        Err(Refusal::Ticket(TicketError::Empty))
    );
    assert_eq!(
        admit(&attempt(&"t".repeat(200)), &Policy::default()),
        Err(Refusal::Ticket(TicketError::TooLong))
    );
}

/// A second login on one connection is not something a real client does.
#[test]
fn a_connection_may_log_somebody_in_only_once() {
    let again = LoginAttempt {
        already_authenticated: true,
        ..attempt("ticket")
    };

    assert_eq!(
        admit(&again, &Policy::default()),
        Err(Refusal::AlreadyAuthenticated)
    );
}

#[test]
fn a_blocked_visitor_may_not_try_a_ticket() {
    let blocked = LoginAttempt {
        login_blocked: true,
        ..attempt("ticket")
    };

    assert_eq!(admit(&blocked, &Policy::default()), Err(Refusal::Blocked));
}

/// The order decides which reason a refused client is recorded under, so it is pinned down: a
/// client that fails several checks at once is reported against the first of them.
#[test]
fn the_first_failing_check_is_the_one_reported() {
    let policy = Policy {
        encryption_required: true,
        ..Policy::default()
    };
    let hopeless = LoginAttempt {
        release: "NITRO-9-9-9",
        encrypted: false,
        already_authenticated: true,
        ticket: "",
        login_blocked: true,
    };

    assert_eq!(
        admit(&hopeless, &policy),
        Err(Refusal::EncryptionRequired),
        "encryption is checked first"
    );

    let encrypted = LoginAttempt {
        encrypted: true,
        ..hopeless
    };
    assert_eq!(
        admit(&encrypted, &policy),
        Err(Refusal::UnknownRelease),
        "then the release"
    );

    let known_release = LoginAttempt {
        release: DEFAULT_ALLOWED,
        ..encrypted
    };
    assert_eq!(
        admit(&known_release, &policy),
        Err(Refusal::Ticket(TicketError::Empty)),
        "then the ticket"
    );

    let with_ticket = LoginAttempt {
        ticket: "ticket",
        ..known_release
    };
    assert_eq!(
        admit(&with_ticket, &policy),
        Err(Refusal::AlreadyAuthenticated),
        "then whether this connection is already logged in"
    );

    let fresh = LoginAttempt {
        already_authenticated: false,
        ..with_ticket
    };
    assert_eq!(
        admit(&fresh, &policy),
        Err(Refusal::Blocked),
        "then the block"
    );
}
