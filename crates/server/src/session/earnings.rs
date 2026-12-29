//! What a client asks of the window for what somebody has earned.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const LOOK: Header = Header::new(9308);
const COLLECT: Header = Header::new(9309);
const COLLECT_ALL: Header = Header::new(9310);

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        LOOK => Some(Duration::from_millis(500)),
        COLLECT => Some(Duration::from_secs(1)),
        COLLECT_ALL => Some(Duration::from_secs(3)),
        _ => None,
    }
}

/// Something a client asks of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EarningsRequest {
    /// What there is to collect.
    Look,
    /// Somebody collects the row of this name.
    Collect(String),
    /// Somebody collects every row.
    CollectAll,
}

impl EarningsRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            LOOK => Self::Look,
            COLLECT => Self::Collect(body.read_string()?.into_owned()),
            COLLECT_ALL => Self::CollectAll,
            _ => return Ok(None),
        }))
    }
}
