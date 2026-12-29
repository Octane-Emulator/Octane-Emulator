//! What is asked of the database about people who come back.

use polaris_session::Ticket;

use super::Mark;
use crate::store::{Caller, Login, StoreError};

/// The questions about them.
pub trait ReturnRecords {
    /// Lets somebody use this ticket once more, unless they have a newer one. Whether that is so.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn put_ticket_back(&self, user: i32, ticket: &Ticket) -> Result<bool, StoreError>;

    /// Nobody can use this ticket any more, if it is still the one somebody has.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn void_ticket(&self, user: i32, ticket: &Ticket) -> Result<(), StoreError>;

    /// Somebody calls from here from now on.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn calls_from(&self, user: i32, caller: &Caller) -> Result<(), StoreError>;

    /// The token somebody has from now on, in the place of any other. It is good for nothing yet.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn keep_token(&self, user: i32, mark: Mark, now: i64) -> Result<(), StoreError>;

    /// The tokens of these people are good until then.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database does not take it.
    fn honour_tokens(&self, users: &[i32], until: i64) -> Result<(), StoreError>;

    /// Whose token this is, if it is good. It is so no more.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn spend_token(&self, mark: Mark, now: i64) -> Result<Option<i32>, StoreError>;

    /// Lets this user in as if they had a ticket.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the database cannot say.
    fn let_back_in(&self, user: i32, caller: &Caller, now: i64) -> Result<Login, StoreError>;
}
