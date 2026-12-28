//! What time it is outside the hotel, for what goes on while a room is closed.

use std::time::{SystemTime, UNIX_EPOCH};

/// How many seconds it is since 1970.
pub(crate) fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}
