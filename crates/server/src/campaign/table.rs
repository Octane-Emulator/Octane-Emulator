//! Campaigns in the database.

use mysql::PooledConn;
use polaris_persistence::Prepared;

use super::{Campaign, Schedule, Window};
use crate::store::{StoreError, if_there};

/// The campaigns there are. There are none in a hotel whose database is older than they.
pub(crate) fn all(conn: &mut Prepared<PooledConn>) -> Result<Schedule, StoreError> {
    let rows = conn.exec(
        "SELECT code, enabled, starts_at, ends_at FROM campaign_schedule",
        (),
    );
    let rows: Vec<(String, bool, i64, i64)> = if_there(rows)?.unwrap_or_default();
    let campaign = |(code, is_on, starts_at, ends_at)| {
        let window = Window { starts_at, ends_at };
        (code, Campaign { is_on, window })
    };
    Ok(rows.into_iter().map(campaign).collect())
}
