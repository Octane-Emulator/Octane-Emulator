//! The single-sign-on ticket a client logs in with.
//!
//! A ticket is a credential, so it is wrapped rather than passed around as a bare string, and its
//! [`Debug`] redacts it: a type whose `Debug` prints a credential will eventually print one into a
//! log, however careful every call site is today.

use std::fmt;

/// The length the reference implementation's input guard allows.
///
/// Not the effective limit: see [`MAX_LENGTH`].
pub const GUARD_LENGTH: usize = 512;

/// The length a ticket may actually be.
///
/// The reference implementation checks a ticket twice — its input guard allows 512 characters and
/// the login handler then rejects anything over 128 — so the stricter of the two decides, and 512
/// never has an effect. Both are kept here, the contradiction named rather than quietly resolved,
/// because a hotel configured against one of them would otherwise behave differently here.
pub const MAX_LENGTH: usize = 128;

/// A ticket that has passed validation.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Ticket(String);

impl Ticket {
    /// The ticket itself, for handing to whatever resolves it to an account.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Prints the ticket's length and nothing else: a credential must not reach a log by accident.
impl fmt::Debug for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Ticket(<redacted, {} characters>)", self.0.len())
    }
}

/// Why a ticket was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum TicketError {
    /// No ticket, or nothing but the spaces that are stripped from one.
    #[error("the ticket is empty")]
    Empty,
    /// Longer than [`MAX_LENGTH`].
    #[error("the ticket is longer than {MAX_LENGTH} characters")]
    TooLong,
}

/// Strips the spaces a client may have in its ticket, as the reference implementation does before
/// looking at one.
#[must_use]
pub fn normalize(raw: &str) -> String {
    raw.replace(' ', "")
}

/// Normalises a ticket and checks it is usable.
///
/// # Errors
///
/// [`TicketError::Empty`] if nothing is left once spaces are stripped, [`TicketError::TooLong`] if
/// what is left is over [`MAX_LENGTH`].
pub fn validate(raw: &str) -> Result<Ticket, TicketError> {
    let ticket = normalize(raw);

    if ticket.is_empty() {
        return Err(TicketError::Empty);
    }
    // Counted in characters, not bytes, as the reference implementation's `String.length()` does.
    if ticket.chars().count() > MAX_LENGTH {
        return Err(TicketError::TooLong);
    }

    Ok(Ticket(ticket))
}
