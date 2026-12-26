//! Who may connect, and what must happen before a login counts.
//!
//! This crate is the hotel's front door. Everything a client says here is attacker-controlled: the
//! address it appears to come from, the release it claims to be, the ticket it offers. So, as in
//! [`polaris_net`](../polaris_net/index.html), every rule is a pure decision that can be tested
//! exhaustively without a socket or a database behind it.
//!
//! - [`visitor`] decides who a connection counts as, which is what makes a per-client limit mean
//!   anything.
//! - [`limits`] counts what each visitor is using and who is serving a block for failed logins.
//! - [`release`] and [`ticket`] check the two pieces of text a client offers.
//! - [`handshake`] puts them in the order the login is actually decided in.
//!
//! # What is deliberately absent
//!
//! Resolving a ticket to an account, and everything that follows from having one — ranks,
//! permissions, resuming a session, turning away a second login of the same account. All of that
//! needs a database. An abstraction for it written now would be a guess at a shape, so it waits for
//! the persistence layer, where the real thing can inform it.

pub mod handshake;
pub mod limits;
pub mod release;
pub mod ticket;
pub mod visitor;

pub use handshake::{LoginAttempt, Policy, Refusal, admit};
pub use limits::{ConnectionLimits, FAILURE_CAPACITY, Limits};
pub use ticket::{Ticket, TicketError};
pub use visitor::Visitor;
