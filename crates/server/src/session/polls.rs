//! What a client asks and answers about polls.

use std::time::Duration;

use polaris_protocol::{Header, PacketReader, ReadError};

use crate::poll::{MOST_PARTS, Reply};

const READ: Header = Header::new(109);
const DECLINE: Header = Header::new(1773);
const ANSWER: Header = Header::new(3505);

/// How soon a client may ask the same thing again.
pub(super) const fn pause_after(header: Header) -> Option<Duration> {
    match header {
        READ | DECLINE => Some(Duration::from_secs(1)),
        ANSWER => Some(Duration::from_millis(250)),
        _ => None,
    }
}

/// Something about a poll.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollRequest {
    /// Somebody wants to take part in this one.
    Read(i32),
    /// Somebody does not.
    Decline(i32),
    /// Somebody answers a question. `None` when it is more than anybody can say.
    Answer(Option<Reply>),
}

impl PollRequest {
    pub(super) fn read(
        header: Header,
        body: &mut PacketReader<'_>,
    ) -> Result<Option<Self>, ReadError> {
        Ok(Some(match header {
            READ => Self::Read(body.read_i32()?),
            DECLINE => Self::Decline(body.read_i32()?),
            ANSWER => {
                let (poll, question, count) =
                    (body.read_i32()?, body.read_i32()?, body.read_i32()?);
                if !(1..=MOST_PARTS).contains(&count) {
                    return Ok(Some(Self::Answer(None)));
                }
                let parts = (0..count).map(|_| Ok(body.read_string()?.into_owned()));
                let parts: Result<_, ReadError> = parts.collect();
                Self::Answer(Reply::new(poll, question, parts?))
            }
            _ => return Ok(None),
        }))
    }
}
