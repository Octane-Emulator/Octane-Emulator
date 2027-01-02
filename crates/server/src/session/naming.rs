//! What a client asks about another name.

use std::time::Duration;

use octane_protocol::{Header, PacketReader, ReadError};

const CHECK: Header = Header::new(3950);
const TAKE: Header = Header::new(2977);
const OFFER: Header = Header::new(10_316);
const BUY: Header = Header::new(10_318);
const KEPT: Header = Header::new(10_328);
const LET_GO: Header = Header::new(10_330);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        OFFER | KEPT => Some(Duration::from_secs(1)),
        BUY => Some(Duration::from_secs(2)),
        _ => None,
    }
}

/// Something about another name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamingRequest {
    /// Whether they could be called this.
    Check(String),
    /// They want to be, now.
    Take(String),
    /// They want to know what it costs to be allowed another name.
    Offer,
    /// They pay that.
    Buy,
    /// They want to know which names they had before are kept for them.
    Kept,
    /// Anybody can have this one of them.
    LetGo(i32),
}

impl NamingRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            CHECK => Self::Check(body.read_string()?.into_owned()),
            TAKE => Self::Take(body.read_string()?.into_owned()),
            OFFER => Self::Offer,
            BUY => Self::Buy,
            KEPT => Self::Kept,
            LET_GO => Self::LetGo(body.read_i32()?),
            _ => return Ok(None),
        }))
    }
}
