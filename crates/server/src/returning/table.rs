//! People who come back, in the database.

use mysql::TxOpts;
use polaris_session::Ticket;

use super::Mark;
use super::records::ReturnRecords;
use crate::store::{Caller, Login, MySqlStore, StoreError};

/// How many people are told of at once.
const AT_ONCE: usize = 500;

impl ReturnRecords for MySqlStore {
    fn put_ticket_back(&self, user: i32, ticket: &Ticket) -> Result<bool, StoreError> {
        let mut conn = self.conn()?;
        let done = conn.exec_iter(
            "UPDATE users SET auth_ticket = ? \
             WHERE id = ? AND (auth_ticket = '' OR auth_ticket IS NULL) LIMIT 1",
            (ticket.as_str(), user),
        )?;
        Ok(done.affected_rows() > 0)
    }

    fn void_ticket(&self, user: i32, ticket: &Ticket) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET auth_ticket = '' WHERE auth_ticket = ? AND id = ? LIMIT 1",
            (ticket.as_str(), user),
        )?)
    }

    fn calls_from(&self, user: i32, caller: &Caller) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "UPDATE users SET ip_current = ? WHERE id = ?",
            (caller.address.to_string(), user),
        )?)
    }

    fn keep_token(&self, user: i32, mark: Mark, now: i64) -> Result<(), StoreError> {
        Ok(self.conn()?.exec_drop(
            "INSERT INTO session_recovery_tickets \
             (user_id, token_hash, issued_at, recoverable_until, consumed_at) \
             VALUES (?, ?, FROM_UNIXTIME(?), NULL, NULL) \
             ON DUPLICATE KEY UPDATE token_hash = VALUES(token_hash), \
             issued_at = VALUES(issued_at), recoverable_until = NULL, consumed_at = NULL",
            (user, mark.0.as_slice(), now),
        )?)
    }

    fn honour_tokens(&self, users: &[i32], until: i64) -> Result<(), StoreError> {
        let mut conn = self.conn()?;
        let mut all = conn.transaction(TxOpts::default())?;
        for users in users.chunks(AT_ONCE) {
            let numbers: Vec<String> = users.iter().map(i32::to_string).collect();
            all.exec_drop(
                format!(
                    "UPDATE session_recovery_tickets SET recoverable_until = FROM_UNIXTIME(?) \
                     WHERE consumed_at IS NULL AND recoverable_until IS NULL AND user_id IN ({})",
                    numbers.join(",")
                ),
                (until,),
            )?;
        }
        Ok(all.commit()?)
    }

    fn spend_token(&self, mark: Mark, now: i64) -> Result<Option<i32>, StoreError> {
        let mut conn = self.conn()?;
        let mut spending = conn.transaction(TxOpts::default())?;
        let user: Option<i32> = spending.exec_first(
            "SELECT user_id FROM session_recovery_tickets \
             WHERE token_hash = ? AND consumed_at IS NULL \
             AND recoverable_until >= FROM_UNIXTIME(?) FOR UPDATE",
            (mark.0.as_slice(), now),
        )?;
        let Some(user) = user else {
            return Ok(None);
        };
        spending.exec_drop(
            "UPDATE session_recovery_tickets SET consumed_at = FROM_UNIXTIME(?) \
             WHERE user_id = ? AND consumed_at IS NULL",
            (now, user),
        )?;
        spending.commit()?;
        Ok(Some(user))
    }

    fn let_back_in(&self, user: i32, caller: &Caller, now: i64) -> Result<Login, StoreError> {
        self.admit(user, caller, now)
    }
}
