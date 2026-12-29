//! What the client of somebody who is new asks.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const TOUR: Header = Header::new(1299);
const PICK: Header = Header::new(1822);
const BEGIN: Header = Header::new(9497);
const ADDRESS: Header = Header::new(2557);
const SAY_ADDRESS: Header = Header::new(3965);

/// What a client says of the tour when somebody never wants to see it again.
const NEVER_AGAIN: i32 = 2;

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        ADDRESS => Some(Duration::from_secs(1)),
        BEGIN => Some(Duration::from_secs(2)),
        SAY_ADDRESS => Some(Duration::from_secs(5)),
        _ => None,
    }
}

/// Something of somebody who is new.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewcomerRequest {
    /// They go on with the tour.
    GoOn,
    /// They have seen enough of it, and want no gift either.
    NeverAgain,
    /// They choose a gift, by its place among those they were shown.
    Pick(i32),
    /// They want to begin with a room like this one, or with none if it is 0.
    Begin(i32),
    /// They want to know where their mail goes.
    Address,
    /// It is to go there.
    SayAddress(String),
}

impl NewcomerRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            // Some clients say nothing of why.
            TOUR if body.is_empty() || body.read_i32()? != NEVER_AGAIN => Self::GoOn,
            TOUR => Self::NeverAgain,
            PICK => {
                for _ in 0..3 {
                    body.read_i32()?;
                }
                Self::Pick(body.read_i32()?)
            }
            BEGIN => Self::Begin(body.read_i32()?),
            ADDRESS => Self::Address,
            SAY_ADDRESS => Self::SayAddress(body.read_string()?.into_owned()),
            _ => return Ok(None),
        }))
    }
}
