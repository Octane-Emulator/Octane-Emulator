//! What a client asks about the picnic show.

use std::time::Duration;

use octane_protocol::{Header, PacketReader, ReadError};

const PLAY: Header = Header::new(10_332);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        PLAY => Some(Duration::from_secs(1)),
        _ => None,
    }
}

/// Somebody wants the picnic show in the room they are in: of this city, in this version, or not any more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicnicRequest(pub String);

impl PicnicRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(match header {
            PLAY => Some(Self(body.read_string()?.into_owned())),
            _ => None,
        })
    }
}
