//! What a client asks about the video that is on in a room.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::broadcast::MOST;

const PLAY: Header = Header::new(8001);
const WATCH: Header = Header::new(8002);
const ALLOW: Header = Header::new(8003);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    let milliseconds = match header {
        PLAY => 2000,
        WATCH => 500,
        ALLOW => 200,
        _ => return None,
    };
    Some(Duration::from_millis(milliseconds))
}

/// Something a client asks about the video in a room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoRequest {
    /// Somebody wants everybody to see this, and then these. Nothing ends what is on.
    Play(String, Vec<String>),
    /// Somebody has opened their window, or closed it.
    Watch(bool),
    /// Somebody wants there to be videos in their room, or none.
    Allow(bool),
}

impl VideoRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            PLAY => {
                let video = body.read_string()?.into_owned();
                let count = usize::try_from(body.read_i32()?).unwrap_or_default();
                let list = (0..count.min(MOST)).map(|_| Ok(body.read_string()?.into_owned()));
                Self::Play(video, list.collect::<Result<_, ReadError>>()?)
            }
            WATCH => Self::Watch(body.read_i32()? == 1),
            ALLOW => Self::Allow(body.read_i32()? == 1),
            _ => return Ok(None),
        }))
    }
}
