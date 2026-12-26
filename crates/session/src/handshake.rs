//! What must hold before a login counts.
//!
//! The reference implementation checks these one after another at the top of its login handler and
//! closes the connection on the first that fails. The order is kept, because it decides which
//! reason a refused client is recorded under, and a refusal recorded under the wrong reason is a
//! fault diagnosed twice before it is found.
//!
//! This is a decision, not an action: it reads nothing and writes nothing, which is why it can be
//! tested exhaustively. Resolving a ticket to an account is deliberately not here — that needs a
//! database, and until there is one an abstraction for it would be shape without substance.

use crate::release;
use crate::ticket::{self, Ticket, TicketError};

/// What the hotel requires of a client.
#[derive(Debug, Clone, Copy)]
pub struct Policy<'a> {
    /// The releases this hotel serves, separated by `;` or `,`. Empty means
    /// [`release::DEFAULT_ALLOWED`].
    pub allowed_releases: &'a str,
    /// Whether a client must have completed encryption before it may log in.
    pub encryption_required: bool,
}

impl Default for Policy<'_> {
    fn default() -> Self {
        Self {
            allowed_releases: release::DEFAULT_ALLOWED,
            encryption_required: false,
        }
    }
}

/// What a client has told the server by the time it tries to log in.
#[derive(Debug, Clone, Copy)]
pub struct LoginAttempt<'a> {
    /// The release it announced, or `""` if it announced none.
    pub release: &'a str,
    /// Whether it completed encryption.
    pub encrypted: bool,
    /// Whether this connection has already logged somebody in.
    pub already_authenticated: bool,
    /// The ticket it is logging in with.
    pub ticket: &'a str,
    /// Whether its visitor is serving a block — see
    /// [`ConnectionLimits::is_login_blocked`](crate::limits::ConnectionLimits::is_login_blocked).
    pub login_blocked: bool,
}

/// Why a login was refused. Every one of these closes the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    /// The hotel requires encryption and this client has none.
    #[error("the hotel requires encryption and this client has none")]
    EncryptionRequired,
    /// The client announced a release this hotel does not serve, or none at all.
    #[error("the client release is not one this hotel serves")]
    UnknownRelease,
    /// The ticket could not be used.
    #[error("the ticket was refused: {0}")]
    Ticket(#[from] TicketError),
    /// Somebody is already logged in on this connection.
    ///
    /// A second login on one connection is not a mistake a real client makes, so it is treated as
    /// one that is up to something rather than tidied up after.
    #[error("this connection has already logged somebody in")]
    AlreadyAuthenticated,
    /// Too many failed logins from this visitor too recently.
    #[error("this visitor is serving a block for failed logins")]
    Blocked,
}

/// Decides whether a client may try its ticket, and hands back the ticket if so.
///
/// Passing says only that the attempt is well formed and permitted — whether the ticket names an
/// account is a separate question, answered by whatever holds the accounts, and a ticket that names
/// none is a failed login to be recorded with
/// [`ConnectionLimits::record_failed_login`](crate::limits::ConnectionLimits::record_failed_login).
///
/// # Errors
///
/// The first [`Refusal`] that applies, in the order the reference implementation checks them:
/// encryption, release, ticket, an already authenticated connection, then the block.
pub fn admit(attempt: &LoginAttempt<'_>, policy: &Policy<'_>) -> Result<Ticket, Refusal> {
    if policy.encryption_required && !attempt.encrypted {
        return Err(Refusal::EncryptionRequired);
    }

    if !release::is_allowed(attempt.release, policy.allowed_releases) {
        return Err(Refusal::UnknownRelease);
    }

    let ticket = ticket::validate(attempt.ticket)?;

    if attempt.already_authenticated {
        return Err(Refusal::AlreadyAuthenticated);
    }

    if attempt.login_blocked {
        return Err(Refusal::Blocked);
    }

    Ok(ticket)
}
