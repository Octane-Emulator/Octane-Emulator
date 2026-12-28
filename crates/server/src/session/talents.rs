//! What a client asks about what somebody becomes in the hotel.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

const TRACK: Header = Header::new(196);
const STANDING: Header = Header::new(2127);

/// How soon a client may ask the same thing again.
pub(super) fn pause_after(header: Header) -> Option<Duration> {
    (header == TRACK).then_some(Duration::from_secs(1))
}

/// Something a client asks about talents.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TalentRequest {
    /// It wants to show the track of this name.
    Track(String),
    /// It wants to know at which level of the track of this name somebody is.
    Standing(String),
}

impl TalentRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            TRACK => Self::Track(body.read_string()?.into_owned()),
            STANDING => Self::Standing(body.read_string()?.into_owned()),
            _ => return Ok(None),
        }))
    }
}
