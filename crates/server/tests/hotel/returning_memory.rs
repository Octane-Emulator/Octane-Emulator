//! People who come back, kept without a database.

use std::collections::HashMap;

use polaris_server::account::Account;
use polaris_server::returning::Mark;
use polaris_server::returning::records::ReturnRecords;
use polaris_server::store::{Caller, Login, Store, StoreError};
use polaris_session::Ticket;

use crate::memory::Memory;

/// Who may come back, and by what.
#[derive(Debug, Default)]
pub(crate) struct Returning {
    /// Whose tickets have been used.
    pub(crate) spent: HashMap<i32, Account>,
    /// Which tokens there are, whose, and until when they are good.
    pub(crate) tokens: HashMap<i32, (Mark, i64)>,
    /// Where people have called from since they were back.
    pub(crate) calls: Vec<i32>,
}

impl ReturnRecords for Memory {
    fn put_ticket_back(&self, user: i32, ticket: &Ticket) -> Result<bool, StoreError> {
        let mut tables = self.tables()?;
        let has_another = tables.tickets.values().any(|account| account.id == user);
        let spent = tables.returning.spent.get(&user).cloned();
        let Some(account) = spent.filter(|_| !has_another) else {
            return Ok(false);
        };
        tables.tickets.insert(ticket.as_str().to_owned(), account);
        Ok(true)
    }

    fn void_ticket(&self, user: i32, ticket: &Ticket) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        let is_theirs = |account: &Account| account.id == user;
        if tables.tickets.get(ticket.as_str()).is_some_and(is_theirs) {
            tables.tickets.remove(ticket.as_str());
        }
        Ok(())
    }

    fn calls_from(&self, user: i32, _caller: &Caller) -> Result<(), StoreError> {
        self.tables()?.returning.calls.push(user);
        Ok(())
    }

    fn keep_token(&self, user: i32, mark: Mark, _now: i64) -> Result<(), StoreError> {
        self.tables()?.returning.tokens.insert(user, (mark, 0));
        Ok(())
    }

    fn honour_tokens(&self, users: &[i32], until: i64) -> Result<(), StoreError> {
        let mut tables = self.tables()?;
        for user in users {
            if let Some((_, good_until)) = tables.returning.tokens.get_mut(user) {
                *good_until = until;
            }
        }
        Ok(())
    }

    fn spend_token(&self, mark: Mark, now: i64) -> Result<Option<i32>, StoreError> {
        let mut tables = self.tables()?;
        let is_it = |&(_, &(kept, until)): &(&i32, &(Mark, i64))| kept == mark && until >= now;
        let user = tables.returning.tokens.iter().find(is_it).map(|(&u, _)| u);
        if let Some(user) = user {
            tables.returning.tokens.remove(&user);
        }
        Ok(user)
    }

    fn let_back_in(&self, user: i32, caller: &Caller, now: i64) -> Result<Login, StoreError> {
        let spent = self.tables()?.returning.spent.get(&user).cloned();
        Ok(match (self.ban(user, caller, now)?, spent) {
            (Some(ban), _) => Login::Banned(ban),
            (None, Some(account)) => Login::Known(Box::new(account)),
            (None, None) => Login::UnknownTicket,
        })
    }
}
