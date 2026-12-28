//! What a client asks of the videos in a room.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::cinema::MOST_NEXT;

const SHOW: Header = Header::new(8001);
const WATCH: Header = Header::new(8002);
const OPEN: Header = Header::new(8003);

/// How long a client has to wait before it asks the same again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        SHOW => Some(Duration::from_secs(2)),
        WATCH => Some(Duration::from_millis(500)),
        OPEN => Some(Duration::from_millis(200)),
        _ => None,
    }
}

/// Something a client asks of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CinemaRequest {
    /// Somebody puts on a video, and others after it. An empty one is none.
    Show(String, Vec<String>),
    /// They watch, or no longer do.
    Watch(bool),
    /// Whoever may can put something on in their room, or nobody can.
    Open(bool),
}

impl CinemaRequest {
    /// Reads a request. `None` is one for something else.
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            SHOW => {
                let video = body.read_string()?.into_owned();
                let count = usize::try_from(body.read_i32()?).unwrap_or(0);
                let next: Result<_, ReadError> = (0..count.min(MOST_NEXT))
                    .map(|_| Ok(body.read_string()?.into_owned()))
                    .collect();
                Self::Show(video, next?)
            }
            WATCH => Self::Watch(body.read_i32()? == 1),
            OPEN => Self::Open(body.read_i32()? == 1),
            _ => return Ok(None),
        }))
    }
}
