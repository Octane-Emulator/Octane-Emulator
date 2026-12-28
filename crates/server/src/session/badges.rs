//! What a client may ask about badges.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::badge::WORN;

const WEAR: Header = Header::new(644);
const WORN_BY: Header = Header::new(2091);
const ALL: Header = Header::new(2769);

/// How soon a client may ask the same thing again.
pub(super) fn pause_after(header: Header) -> Option<Duration> {
    (header == WEAR).then_some(Duration::from_millis(250))
}

/// Something a client asks about badges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BadgeRequest {
    /// Which somebody has.
    All,
    /// Which a user wears.
    WornBy(i32),
    /// Somebody wants to wear these and no others, each after the place it is to go to. A code that is none leaves a place
    /// empty.
    Wear(Vec<(i32, String)>),
}

impl BadgeRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            ALL => Self::All,
            WORN_BY => Self::WornBy(body.read_i32()?),
            WEAR => {
                let wanted =
                    (0..WORN).map(|_| Ok((body.read_i32()?, body.read_string()?.into_owned())));
                Self::Wear(wanted.collect::<Result<_, ReadError>>()?)
            }
            _ => return Ok(None),
        }))
    }
}
