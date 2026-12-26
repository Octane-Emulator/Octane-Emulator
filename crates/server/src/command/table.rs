//! What people have typed.

use mysql::PooledConn;
use polaris_persistence::Prepared;

use super::Entry;
use crate::store::StoreError;

/// How much of a line the log holds.
const LOGGED_LENGTH: usize = 256;

/// Writes down what somebody has typed.
pub(crate) fn log(conn: &mut Prepared<PooledConn>, entry: &Entry) -> Result<(), StoreError> {
    let line: String = entry.line.chars().take(LOGGED_LENGTH).collect();
    Ok(conn.exec_drop(
        "INSERT INTO commandlogs (user_id, `timestamp`, command, params, succes) \
         VALUES (?, ?, ?, ?, ?)",
        (
            entry.user,
            entry.at,
            entry.command,
            line,
            if entry.is_done { "yes" } else { "no" },
        ),
    )?)
}
